# Flujo de trabajo de Sonovia

Guía única para preparar el equipo, compilar, descargar las voces, ejecutar la
app y usar el CLI. Sonovia no necesita FFmpeg ni binarios externos: el
ensamblado MP3 es nativo en Rust.

Sonovia se distribuye bajo **GPL-3.0-or-later**. La build normal incluye el
motor de voz sin conexión; consulta [`LICENSING.md`](LICENSING.md) y
[`../THIRD_PARTY_LICENSES.md`](../THIRD_PARTY_LICENSES.md).

## 1. Requisitos

| Herramienta | Versión | Uso |
| --- | --- | --- |
| Git | reciente | Clonar el repositorio. |
| Node.js | 20.19+ o 22.12+ | Frontend, Vite y Tauri CLI. |
| npm | incluido con Node | Dependencias del frontend. |
| Rust estable | 1.88+ para el núcleo y el CLI | Crates y CLI. |
| Rust estable | 1.90+ para el escritorio | Shell Tauri. |
| Red | primera compilación | Descargar las librerías estáticas de sherpa-onnx. |

El workspace raíz no enlaza GTK ni WebKit y mantiene un MSRV menor. El
workspace independiente `apps/desktop/src-tauri` exige Rust 1.90 por sus
dependencias de Tauri.

Instala Rust con `rustup` para tener también `rustfmt`, Clippy y el toolchain
correcto:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
rustup component add rustfmt clippy rust-analyzer
```

### Linux

La app usa WebKitGTK 4.1 y GStreamer. En Ubuntu o Debian:

```bash
sudo apt-get update
sudo apt-get install -y build-essential pkg-config \
  libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev librsvg2-dev \
  libayatana-appindicator3-dev libxdo-dev libssl-dev patchelf libfuse2 \
  gstreamer1.0-plugins-good gstreamer1.0-plugins-ugly gstreamer1.0-libav
```

Nombres equivalentes en otras distribuciones:

| Distribución | Paquetes |
| --- | --- |
| Fedora | `webkit2gtk4.1-devel`, `gtk3-devel`, `libsoup3-devel`, `librsvg2-devel`, `gstreamer1-plugins-good`, `gstreamer1-plugins-ugly-free` |
| openSUSE | `webkit2gtk4.1-devel`, `gtk3-devel`, `libsoup3-devel`, `librsvg2-devel`, `gstreamer-plugins-good`, `gstreamer-plugins-ugly` |
| Arch | `webkit2gtk-4.1`, `gtk3`, `libsoup3`, `librsvg`, `gst-plugins-good`, `gst-plugins-ugly` |

Los plugins de GStreamer decodifican MP3 dentro de WebKitGTK. El AppImage los
incluye; el DEB los declara como dependencia.

### Windows

- Windows 10 u 11 x86_64.
- Node.js 20.19+ o 22.12+.
- Rust estable con el toolchain MSVC.
- Visual Studio Build Tools con **Desarrollo para el escritorio con C++** y el
  Windows SDK.
- WebView2. Viene con Windows 10/11 modernos; si falta, los instaladores NSIS y
  MSI descargan el bootstrapper oficial.

Comprueba el toolchain:

```powershell
rustup default stable-x86_64-pc-windows-msvc
rustc --version
```

## 2. Clonar e instalar

```bash
git clone https://github.com/carlosgarcia-tech/sonovia.git
cd sonovia
```

El frontend de escritorio tiene su propio `package.json`:

```bash
cd apps/desktop
npm ci
```

`npm ci` instala exactamente las versiones de `package-lock.json`. Usa
`npm install` solo si vas a añadir o actualizar dependencias.

## 3. Compilar el núcleo y el CLI

```bash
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
funciona igual.

## 4. Modelos de voz locales

Los modelos no están en el repositorio ni en el instalador: entre las dos voces
pesan unos 149 MB.

### 4.1 Descarga desde la app

Al elegir «Sin conexión (CPU)» la app comprueba si las dos voces están
instaladas. Si falta alguna, abre un diálogo con el tamaño de la descarga
(149 MB), descarga los paquetes desde GitHub, muestra el avance por voz y por
fase (descarga, verificación, descompresión e instalación) y permite cancelar en
cualquier momento.

Cada paquete se guarda en `models/.downloads/`; la app comprueba el tamaño y el
SHA-256 fijado en [`crates/models/src/spec.rs`](../crates/models/src/spec.rs), lo
descomprime en un directorio temporal y solo entonces lo mueve a
`models/<voz>/`. Una descarga cancelada, truncada o corrupta no deja ninguna voz
válida a medias, y la app copia `espeak-ng-data` a la voz inglesa cuando su
paquete no lo incluye.

La estructura que espera el motor es una carpeta por voz:

```text
~/.local/share/tech.carlosgarcia.sonovia/models/
├── es_MX-claude-high/
│   ├── model.onnx
│   ├── tokens.txt
│   └── espeak-ng-data/
└── en_US-libritts_r-medium/
    ├── model.onnx
    ├── tokens.txt
    └── espeak-ng-data/
```

La app de escritorio usa ese directorio. La CLI no descarga modelos: lee el
mismo directorio o el indicado con `--local-models <directorio>` o la variable
`SONOVIA_LOCAL_MODELS`.

### 4.2 Colocarlos a mano

Si prefieres preparar las voces antes de abrir la app, o usas la CLI en otro
equipo, descarga los dos paquetes oficiales con los comandos de tu plataforma:

### Linux

```sh
mkdir -p /tmp/piper && cd /tmp/piper
base=https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models
curl -L -O "$base/vits-piper-es_MX-claude-high.tar.bz2"
curl -L -O "$base/vits-piper-en_US-libritts_r-medium.tar.bz2"
tar -xjf vits-piper-es_MX-claude-high.tar.bz2
tar -xjf vits-piper-en_US-libritts_r-medium.tar.bz2
```

### Windows (PowerShell)

Windows 10/11 ya incluye `tar.exe` y `curl.exe`; no hace falta instalar nada.
Si `tar` no reconoce `.tar.bz2`, usa 7-Zip para extraer los dos archivos.

```powershell
$base = "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models"
$work = Join-Path $env:TEMP "piper"
New-Item -ItemType Directory -Force $work | Out-Null
Set-Location $work
curl.exe -L -O "$base/vits-piper-es_MX-claude-high.tar.bz2"
curl.exe -L -O "$base/vits-piper-en_US-libritts_r-medium.tar.bz2"
tar -xjf vits-piper-es_MX-claude-high.tar.bz2
tar -xjf vits-piper-en_US-libritts_r-medium.tar.bz2
```

Los paquetes se publican sin un SHA-256 en la tarjeta. La app fija estos
archivos; puedes comprobar la descarga manual con `sha256sum` (o
`Get-FileHash -Algorithm SHA256` en PowerShell):

| Voz | Tamaño | SHA-256 |
| --- | --- | --- |
| `es_MX-claude-high` | 67 207 890 B | `ec33fb689c248fe64810aab564cba97babf0f506672cfd404928d46e751a4721` |
| `en_US-libritts_r-medium` | 82 038 311 B | `10dc268f3e371696d721486123e2705a9fc1faa113491979fde4d88dba1f1b1c` |

Además, `tar -tjf archivo.tar.bz2` (o `tar.exe -tjf` en Windows) debe listar el
contenido sin errores; si falla, vuelve a descargar.

Cada paquete trae el `.onnx`, `tokens.txt`, `espeak-ng-data/` y la tarjeta del
modelo. Copia los archivos con los nombres que espera Sonovia.

### Copiar los archivos

Desde el directorio donde extrajiste los paquetes (`/tmp/piper` o
`$env:TEMP\piper`):

```sh
models="$HOME/.local/share/tech.carlosgarcia.sonovia/models"
mkdir -p "$models/es_MX-claude-high" "$models/en_US-libritts_r-medium"

cp vits-piper-es_MX-claude-high/es_MX-claude-high.onnx \
  "$models/es_MX-claude-high/model.onnx"
cp vits-piper-es_MX-claude-high/tokens.txt \
  "$models/es_MX-claude-high/tokens.txt"

cp vits-piper-en_US-libritts_r-medium/en_US-libritts_r-medium.onnx \
  "$models/en_US-libritts_r-medium/model.onnx"
cp vits-piper-en_US-libritts_r-medium/tokens.txt \
  "$models/en_US-libritts_r-medium/tokens.txt"
```

`espeak-ng-data` tiene el mismo contenido en las dos voces, pero el motor lo
busca **dentro de cada carpeta de voz**, así que hay que copiarlo dos veces. El
comando borra el destino antes de copiar: así se puede repetir sin acabar con
`espeak-ng-data/espeak-ng-data`.

```sh
for voice in es_MX-claude-high en_US-libritts_r-medium; do
  rm -rf "$models/$voice/espeak-ng-data"
  cp -R vits-piper-es_MX-claude-high/espeak-ng-data \
    "$models/$voice/espeak-ng-data"
done
```

En PowerShell:

```powershell
$models = Join-Path $env:APPDATA "tech.carlosgarcia.sonovia\models"
New-Item -ItemType Directory -Force "$models\es_MX-claude-high" | Out-Null
New-Item -ItemType Directory -Force "$models\en_US-libritts_r-medium" | Out-Null

Copy-Item "vits-piper-es_MX-claude-high\es_MX-claude-high.onnx" `
  "$models\es_MX-claude-high\model.onnx"
Copy-Item "vits-piper-es_MX-claude-high\tokens.txt" `
  "$models\es_MX-claude-high\tokens.txt"

Copy-Item "vits-piper-en_US-libritts_r-medium\en_US-libritts_r-medium.onnx" `
  "$models\en_US-libritts_r-medium\model.onnx"
Copy-Item "vits-piper-en_US-libritts_r-medium\tokens.txt" `
  "$models\en_US-libritts_r-medium\tokens.txt"

foreach ($voice in "es_MX-claude-high", "en_US-libritts_r-medium") {
  $dest = "$models\$voice\espeak-ng-data"
  if (Test-Path $dest) { Remove-Item -Recurse -Force $dest }
  Copy-Item -Recurse "vits-piper-es_MX-claude-high\espeak-ng-data" $dest
}
```

Si el paquete inglés ya incluye su propio `espeak-ng-data`, puedes copiar el
suyo en lugar del español; el contenido es equivalente. Los modelos son
Apache-2.0 (`es_MX-claude-high`) y CC BY 4.0 (`en_US-libritts_r-medium`); las
atribuciones están en
[`../THIRD_PARTY_LICENSES.md`](../THIRD_PARTY_LICENSES.md).

El motor local carga un solo modelo a la vez, en dos hilos, y sintetiza un
fragmento cada vez. Nunca cambia solo a Edge ni cae a Edge ante un fallo: si el
modelo falta o falla, el error es `E_LOCAL_MODEL` o el del motor local.

## 5. Usar el CLI

El CLI comparte el formato de base y los casos de uso, pero usa su propia ruta
de almacenamiento indicada con `--store` (por defecto `sonovia.db`).

```bash
# Ver metadatos y capítulos
cargo run -p sonovia-cli -- inspect --input libro.epub --pretty

# Extraer un capítulo a texto
cargo run -p sonovia-cli -- extract --input libro.pdf --chapter 3

# Texto suelto con Edge (motor por defecto)
cargo run -p sonovia-cli -- tts --input texto.txt \
  --audio-out texto.mp3 --metadata-out texto.json

# Texto suelto sin conexión
cargo run -p sonovia-cli -- tts --engine local \
  --local-models "$HOME/.local/share/tech.carlosgarcia.sonovia/models" \
  --input texto.txt --audio-out texto.mp3 --metadata-out texto.json

# Renderizar un capítulo en una base concreta
cargo run -p sonovia-cli -- render \
  --input libro.epub \
  --chapter 1 \
  --store library.db

# Renderizar sin conexión (una voz por idioma, un modelo a la vez)
cargo run -p sonovia-cli -- render \
  --input libro.epub \
  --chapter 1 \
  --store library.db \
  --engine local \
  --local-models "$HOME/.local/share/tech.carlosgarcia.sonovia/models"

# Ensamblar los capítulos validados
cargo run -p sonovia-cli -- assemble \
  --input libro.epub \
  --store library.db \
  --output audiolibro

# Consultar, guardar o borrar una marca
cargo run -p sonovia-cli -- progress --input libro.epub --store library.db --chapter 1
cargo run -p sonovia-cli -- progress --input libro.epub --store library.db \
  --chapter 1 --position-ms 120000
cargo run -p sonovia-cli -- progress --input libro.epub --store library.db \
  --chapter 1 --clear
```

`--engine` aplica el preset del motor antes que las demás capas; el resto de
opciones (`--voice`, `--english-voice`, `--format`, `--rate`, etc.) se pueden
sobrescribir. En local, `--format mp3-22k-96k` es el único formato válido y las
voces son `es_MX-claude-high` y `en_US-libritts_r-medium`.

El primer render de un capítulo fija su motor y sus dos voces. Un render
posterior con otro motor u otra voz falla con `E_RENDER_PROFILE`; el audio ya
generado no se borra. En la app, ese fallo abre el diálogo **Capítulo sin
terminar**, que ofrece «Terminar con la voz anterior» (recomendada) o «Rehacer
completo»:

- **Terminar con la voz anterior** reconstruye el sintetizador del motor
  guardado y sintetiza solo los fragmentos que faltan. Con Edge necesita
  conexión y envía ese texto a Microsoft; con la voz local, si faltan los
  modelos, la app ofrece descargarlos y reintenta.
- **Rehacer completo** borra los fragmentos, el perfil y la marca de
  reproducción de ese capítulo, y lo vuelve a generar entero con la voz actual.
  Los demás capítulos no cambian.
- **Cancelar** no modifica nada.

El CLI usa siempre el modo `current`; para terminar o rehacer un capítulo hay
que hacerlo desde la app. Un segundo render simultáneo responde
`E_RENDER_BUSY` y no toca la base.

La app de escritorio **no** usa `library.db` ni `sonovia.toml`: usa `sonovia.db`
en su directorio de datos y la configuración de síntesis por defecto.

## 6. App de escritorio

### Desarrollo

Desde `apps/desktop`:

```bash
npm run tauri dev
```

Qué ocurre:

1. Tauri ejecuta `npm run dev` como `beforeDevCommand`.
2. Vite escucha en `http://localhost:1420` con puerto fijo y sin respaldo.
3. Se compila el shell Rust la primera vez; puede tardar varios minutos.
4. Se abre una ventana nativa con la GUI.

No ejecutes la GUI con `cargo run`: el binario de escritorio espera el frontend
de Vite y la configuración de Tauri. Para el núcleo y el CLI sí se usa Cargo.

Para trabajar solo con HTML, CSS y TypeScript, o para ejecutar Playwright:

```bash
cd apps/desktop
npm run dev
```

Abre `http://localhost:1420/?mock=1`. El parámetro `mock` carga un backend en
memoria con un EPUB de prueba, dos capítulos y un audio de silencio de 12
segundos. Sin `?mock=1`, la interfaz intenta llamar a Tauri y falla porque
`invoke` no existe en un navegador normal. El mock solo se incluye en
desarrollo.

Variantes de fallo para probar errores:

```text
http://localhost:1420/?mock=1&fail=inspect
http://localhost:1420/?mock=1&fail=render
```

### Datos de la aplicación

Al arrancar, Tauri crea el directorio de datos y la base:

| Plataforma | Ruta habitual |
| --- | --- |
| Linux | `$XDG_DATA_HOME/tech.carlosgarcia.sonovia/` o `~/.local/share/tech.carlosgarcia.sonovia/` |
| Windows | `%APPDATA%\tech.carlosgarcia.sonovia\` |

Dentro viven `sonovia.db` y `audio/<libro>-<hash>/`. Los modelos locales, si se
activan, se buscarán en `models/` dentro de ese mismo directorio. Consulta
[`GUI.md`](GUI.md) para el detalle de los datos y de la interfaz.

### Compilar e instalar

```bash
cd apps/desktop
npm run build          # tsc --noEmit + Vite, sin abrir la app
npm run tauri build    # app + instaladores de la plataforma actual
```

El resultado queda en `apps/desktop/src-tauri/target/release/` y los paquetes en
`apps/desktop/src-tauri/target/release/bundle/`.

Para generar solo los formatos de la plataforma actual, desde la raíz:

```bash
# Linux: DEB, RPM y AppImage
./scripts/build-bundles.sh

# Windows (Git Bash): NSIS y MSI
./scripts/build-bundles.sh
```

El script ejecuta `npm ci` y `npm run tauri build -- --bundles <formatos>`. La
feature `local` está activada por defecto; para compilar el shell sin el motor
local:

```bash
cd apps/desktop/src-tauri
cargo build --no-default-features
```

Esa variante sigue necesitando GTK/WebKit y no incluye la voz sin conexión.

Los tags `vX.Y.Z` lanzan el workflow de release, que repite las pruebas y crea
un *draft release* con los cinco instaladores. El draft se publica manualmente.

### Flujo de uso

1. Importa un EPUB o PDF. La app extrae capítulos y muestra su estado.
2. Elige el motor: **Edge** (en línea, predeterminado) o **voz local** (sin
   conexión, requiere los modelos de la sección 4).
3. Renderiza el capítulo. La app bloquea las acciones incompatibles, muestra el
   avance por fragmento y nunca mezcla motores ni voces dentro de un capítulo.
4. Ensambla el capítulo y escúchalo en el reproductor integrado; la posición se
   guarda y se reanuda al volver a abrirlo.

## 7. Pruebas y compuerta de calidad

### Núcleo Rust

Desde la raíz:

```bash
./scripts/check.sh
```

El script ejecuta, en orden:

```bash
cargo fmt --all -- --check
cargo check --workspace --all-targets --all-features
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```

No incluye el shell Tauri para no exigir GTK/WebKit en el núcleo.

Ruta sin motor local (debe seguir compilando y reportando `E_CONFIG`):

```bash
cargo test -p sonovia-cli --no-default-features
```

Prueba real de los modelos (necesita las descargas de la sección 4):

```bash
SHERPA_ONNX_ARCHIVE_DIR=/ruta/a/sherpa-libs \
SONOVIA_LOCAL_MODELS="$HOME/.local/share/tech.carlosgarcia.sonovia/models" \
cargo test -p sonovia-tts --features local --test local_models -- --ignored
```

Descarga real de las dos voces desde GitHub y comprobación de los SHA-256
fijados (unos 150 MB):

```bash
cargo test -p sonovia-models -- --ignored
```

### Shell Tauri

```bash
cd apps/desktop/src-tauri
cargo test
cargo clippy --all-targets -- -D warnings
cargo check --no-default-features
```

### Frontend

```bash
cd apps/desktop
npm run build
npm test
```

### Pruebas de interfaz con Playwright

La primera vez hay que instalar el navegador:

```bash
cd apps/desktop
npx playwright install chromium
npm run test:e2e
```

Playwright levanta Vite en `127.0.0.1:1420`, usa Chromium y carga `?mock=1`.
No arranca Tauri ni necesita GTK/WebKit. El CI compila y prueba la app real en
Linux y Windows.

## 8. Reiniciar los datos locales

Cierra la app antes de borrar nada.

```bash
# Linux (ruta por defecto de XDG)
rm -rf ~/.local/share/tech.carlosgarcia.sonovia
```

```powershell
# Windows PowerShell
Remove-Item -Recurse -Force "$env:APPDATA\tech.carlosgarcia.sonovia"
```

Esto elimina la base, los fragmentos, las marcas, todos los MP3 y también
`models/`, con las voces locales descargadas. Es irreversible: habrá que
importar, renderizar y volver a descargar o copiar las voces.

Si solo quieres liberar audio, borra `audio/` dentro de ese directorio y
conserva `sonovia.db` y `models/`.

Si quieres conservar las voces, sácalas del directorio antes de borrarlo:

```bash
# Linux
models=~/.local/share/tech.carlosgarcia.sonovia/models
rm -rf ~/sonovia-models
mv "$models" ~/sonovia-models
rm -rf ~/.local/share/tech.carlosgarcia.sonovia
# tras volver a abrir la app:
mkdir -p ~/.local/share/tech.carlosgarcia.sonovia
mv ~/sonovia-models ~/.local/share/tech.carlosgarcia.sonovia/models
```

```powershell
# Windows PowerShell
$models = "$env:APPDATA\tech.carlosgarcia.sonovia\models"
if (Test-Path "$env:USERPROFILE\sonovia-models") {
  Remove-Item -Recurse -Force "$env:USERPROFILE\sonovia-models"
}
Move-Item $models "$env:USERPROFILE\sonovia-models"
Remove-Item -Recurse -Force "$env:APPDATA\tech.carlosgarcia.sonovia"
# tras volver a abrir la app:
New-Item -ItemType Directory -Force "$env:APPDATA\tech.carlosgarcia.sonovia" | Out-Null
Move-Item "$env:USERPROFILE\sonovia-models" "$env:APPDATA\tech.carlosgarcia.sonovia\models"
```

Las voces ocupan unos 150 MB. Sin `models/`, la app vuelve a pedir la descarga
al activar la voz local; el resto de la biblioteca funciona igual.

## 9. Problemas comunes

- **`gdk-3.0` o `webkit2gtk` no encontrados**: faltan los paquetes de la
  sección 1. El workspace del núcleo no los necesita; solo
  `apps/desktop/src-tauri`.
- **La descarga de sherpa-onnx falla**: revisa la red o usa
  `SHERPA_ONNX_ARCHIVE_DIR` con el `.tar.bz2` ya descargado.
- **`E_LOCAL_MODEL`**: falta un archivo del modelo. En la app, elegir la voz
  sin conexión ofrece descargarlos; en la CLI, comprueba la estructura de la
  sección 4.
- **`E_MODEL_*` al descargar**: `E_MODEL_NETWORK` (red), `E_MODEL_CHECKSUM`
  (archivo alterado o truncado), `E_MODEL_ARCHIVE` (paquete inválido),
  `E_MODEL_CANCELLED` (cancelado) y `E_MODEL_BUSY` (ya hay una descarga). El
  diálogo permite reintentar y no deja modelos a medias.
- **`E_CONFIG` con `--engine local`**: la build se hizo con
  `--no-default-features` o sin la feature `local`.
- **`E_RENDER_PROFILE`**: el capítulo se empezó a renderizar con otro motor o
  con otras voces. La app pregunta si terminarlo con la voz anterior o rehacerlo
  completo; cancelar no cambia nada.
- **`E_RENDER_BUSY`**: ya hay un capítulo renderizándose, por ejemplo desde otra
  ventana. Espera a que termine; la base no se modifica.
- **`E_NETWORK`, `E_TIMEOUT` o `E_UNAVAILABLE` con Edge**: Edge TTS es un
  servicio externo de Microsoft. Comprueba la conexión, el proxy y los
  cortafuegos; el texto sale de la máquina durante la síntesis.
- **Errores de documento**: `E_DOC_PARSE` (EPUB/PDF dañado), `E_DOC_EMPTY` (sin
  capa de texto, por ejemplo un PDF escaneado; no hay OCR) o `E_DOC_ENCRYPTED`
  (DRM).
- **El puerto 1420 está ocupado**: Vite usa `strictPort: true`. Detén el proceso
  con `lsof -i :1420` o `ss -ltnp | grep 1420`, o reinicia la sesión.
- **La ventana queda en blanco**: comprueba que Vite sirve
  `http://localhost:1420`, revisa la consola del webview y reinicia tras
  cambiar la CSP o el protocolo `asset`.
- **No se oye audio en Linux**: instala
  `gstreamer1.0-plugins-good gstreamer1.0-plugins-ugly` y, en RPM, los
  equivalentes de tu distribución.
- **El AppImage no arranca en Ubuntu 22.04+**: puede faltar FUSE 2
  (`libfuse2`).
- **El instalador de Windows advierte**: no está firmado; SmartScreen puede
  avisar.
- **`git clone` o `git push` falla con `Permission denied (publickey)`**: usa la
  URL HTTPS o cambia el remoto con
  `git remote set-url origin https://github.com/carlosgarcia-tech/sonovia.git`.

## 10. Referencias

- [`README.md`](../README.md): estado del proyecto y uso rápido.
- [`GUI.md`](GUI.md): manual completo de la interfaz.
- [`ARCHITECTURE.md`](ARCHITECTURE.md): módulos, flujos y contratos.
- [`LICENSING.md`](LICENSING.md): licencia, obligaciones y atribuciones.
- [`decisions/`](decisions/): decisiones de arquitectura.
