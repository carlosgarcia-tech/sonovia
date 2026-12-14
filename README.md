# Sonovia

Sonovia convierte libros digitales en audiolibros. Este repositorio empieza por
la pieza que todo lo demás necesita: un módulo TTS independiente, tipado y
probado.

## Estado actual

Etapas 1 (módulo TTS), 2 (importación de libros), 3 (persistencia y
reanudación), 4 (ensamblado y marcas de posición), 5 (app de escritorio y
reproducción) y 6 (soporte multiplataforma y distribución) están implementadas.
Incluye:

- Contratos puros (`sonovia-domain`).
- Procesamiento de texto para libros y contenido técnico (`sonovia-text`).
- Lectura de EPUB y PDF con detección de capítulos (`sonovia-document`).
- Adaptador Edge TTS con timeouts y reintentos (`sonovia-tts`).
- Casos de uso de síntesis, importación, render, ensamblado y reproducción
  (`sonovia-application`).
- Persistencia SQLite con reanudación por fragmento (`sonovia-persistence`).
- Ensamblado MP3 nativo y manifiesto versionado (`sonovia-audio`).
- CLI `sonovia tts`, `sonovia inspect`, `sonovia extract`, `sonovia render`,
  `sonovia assemble` y `sonovia progress` (`apps/cli`).
- App de escritorio Tauri con frontend TypeScript + Vite (`apps/desktop`):
  importar, listar, renderizar, ensamblar, reproducir y reanudar.
- Instaladores DEB, RPM, AppImage, NSIS y MSI generados en CI.

Consulta `docs/ROADMAP.md`.

## Plataformas soportadas

| Plataforma | Requisitos | Instaladores |
| --- | --- | --- |
| Ubuntu 22.04+ / Debian 12+ | WebKitGTK 4.1, GStreamer | DEB, AppImage |
| Fedora / openSUSE / Arch | WebKitGTK 4.1, GStreamer | RPM, AppImage |
| Windows 10/11 x86_64 | WebView2 | NSIS, MSI |

La lógica de negocio es única: no hay ramas de dominio o aplicación por sistema
operativo. Solo cambian el contenedor Tauri, el webview y el empaquetado. Los
detalles y las diferencias entre WebKitGTK y WebView2 están en el ADR
`docs/decisions/0006-multiplatform.md`.

El ensamblado de audio es nativo: la app une las tramas MP3 en Rust y no
necesita FFmpeg ni ninguna otra herramienta externa en ninguna plataforma.

## Construir y probar

```bash
cargo build --workspace
./scripts/check.sh
```

`scripts/check.sh` es la compuerta de calidad y ejecuta, en orden:

```bash
cargo fmt --all -- --check
cargo check --workspace --all-targets --all-features
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```

Rust no usa ESLint: el compilador verifica sintaxis y tipos, **Clippy** es el
linter y **rustfmt** el formateador. La misma compuerta corre en GitHub Actions
(`.github/workflows/quality.yml`) en cada push a `main` y en cada Pull Request.
La app de escritorio se compila y prueba en jobs separados porque necesita
GTK/WebKit; su frontend usa TypeScript, Vitest y Playwright.

### Si el editor marca errores que el compilador no ve

Un mensaje como:

```text
proc macro server error: cannot find proc-macro server in sysroot `/usr`
```

no es un error del código. Significa que `rust-analyzer` está usando el Rust del
sistema (`/usr`) sin el servidor de macros procedurales. `cargo check` y
`./scripts/check.sh` siguen siendo la fuente de verdad.

La solución recomendada es usar `rustup`, que instala el componente de
`rust-analyzer` junto con el toolchain del proyecto:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
rustup component add rustfmt clippy rust-analyzer
```

Después, recarga VS Code y comprueba que el sysroot ya no es `/usr`:

```bash
rustc --print sysroot
```

El proyecto incluye `.vscode/settings.json` para que el editor use Clippy con
`-D warnings` como diagnóstico, en lugar de limitarse a su análisis interno.

## Uso rápido

```bash
# Texto por stdin -> MP3 por stdout
echo "Capítulo uno. Había una vez..." | cargo run -p sonovia-cli -- tts > capitulo.mp3

# Archivo -> MP3 + metadatos
cargo run -p sonovia-cli -- tts \
  --input capitulo.txt \
  --audio-out capitulo.mp3 \
  --metadata-out capitulo.json \
  --profile book
```

El audio se escribe en stdout o en `--audio-out`. Los metadatos JSON se escriben
en `--metadata-out`. Los logs van siempre a stderr, nunca se mezclan con el
audio.

### Importar un libro

```bash
# Metadatos y capítulos como JSON (schema_version 1)
cargo run -p sonovia-cli -- inspect --input libro.epub --pretty

# Extraer un capítulo a texto plano; puede canalizarse al TTS
cargo run -p sonovia-cli -- extract --input libro.pdf --chapter 3 \
  | cargo run -p sonovia-cli -- tts > capitulo-3.mp3

# O guardar el texto en un archivo
cargo run -p sonovia-cli -- extract --input libro.epub --chapter 1 \
  --output capitulo-1.txt
```

- EPUB: los capítulos salen del índice del libro (NCX o navegación EPUB 3).
  Si no hay índice utilizable, cada documento de lectura es una sección.
- PDF: los capítulos se arman por **cantidad de texto** (unos 30.000
  caracteres, ~30 minutos de audio). Los marcadores del PDF marcan los cortes;
  las entradas más cortas se agrupan con la siguiente y, si no hay marcadores
  utilizables, las páginas se agrupan hasta llegar al objetivo (`Páginas 1-18`).
- Los huecos antes del primer capítulo se agrupan como `Inicio`.
- No hay OCR: un capítulo escaneado o vacío produce `E_DOC_EMPTY`.
- Los documentos cifrados se rechazan con `E_DOC_ENCRYPTED`.

### Renderizar un capítulo con reanudación

```bash
# Sintetiza el capítulo 3 en fragmentos persistidos dentro de library.db
cargo run -p sonovia-cli -- render \
  --input libro.epub \
  --chapter 3 \
  --store library.db \
  --concurrency 4
```

El comando divide el capítulo en fragmentos, los guarda en SQLite y sintetiza
con concurrencia acotada. Cada fragmento queda en estado `pending`,
`synthesizing`, `validated` o `failed`.

- Si vuelves a ejecutar el mismo comando, los fragmentos ya `validated` no se
  sintetizan otra vez; solo se retoma lo pendiente o fallido.
- Si el texto del capítulo cambia, los fragmentos anteriores se invalidan para
  no reutilizar audio de un origen distinto.
- `--max-attempts` limita los intentos por fragmento entre ejecuciones.
- La salida es JSON (`schema_version: 1`) con el total, los ya validados, los
  nuevos y los que siguen fallidos. El código de salida `9` indica un fallo de
  persistencia.
- Usa `--max-segment-chars` para cambiar el tamaño de los fragmentos.

La base de datos es un archivo SQLite normal (WAL) que puedes inspeccionar con
cualquier cliente; el esquema lleva `user_version`. Un build más antiguo se
niega a abrir una base con esquema más nuevo.

### Ensamblar capítulos

```bash
# Une los fragmentos validados en capítulos independientes + manifest.json
cargo run -p sonovia-cli -- assemble \
  --input libro.epub \
  --store library.db \
  --output audiolibro
```

`assemble` recorre los capítulos renderizados del libro y escribe un MP3 por
capítulo (`chapter-0001.mp3`, ...) más `manifest.json` con `schema_version: 1`.
- Solo se ensamblan capítulos con todos sus fragmentos `validated`. Los demás
  aparecen en `skipped` con el motivo, sin abortar el resto.
- Cada capítulo incluye la duración esperada (suma de fragmentos), la medida al
  unir las tramas MP3, la diferencia y si cae dentro de `--tolerance-ms` (1000 ms por
  defecto).
- El código de salida `10` indica un fragmento de audio inválido o un fallo de
escritura, y `11` que el libro no está
  renderizado o no tiene capítulos ensamblables.

### Marcas de posición

```bash
# Guardar, consultar y borrar el punto de reanudación de un capítulo
cargo run -p sonovia-cli -- progress --input libro.epub --store library.db \
  --chapter 1 --position-ms 120000
cargo run -p sonovia-cli -- progress --input libro.epub --store library.db --chapter 1
cargo run -p sonovia-cli -- progress --input libro.epub --store library.db \
  --chapter 1 --clear
```

La posición es el tiempo dentro del MP3 del capítulo (esquema SQLite v3), que
es justo lo que usa el reproductor. La GUI de la Etapa 5 la comparte con el CLI.
La salida es JSON (`schema_version: 1`).

### App de escritorio

```bash
cd apps/desktop
npm install
npm run tauri dev
```

La app abre una ventana con la biblioteca persistida, permite importar un EPUB o
PDF, renderizar capítulos, ensamblar y reproducir con reanudación
automática. Si un capítulo empezó con otra voz, pregunta si terminarlo con la
voz anterior o rehacerlo completo, sin mezclar motores. Los datos viven en el
directorio de datos de la aplicación
(`sonovia.db` y `audio/<libro>-<hash>/`, un directorio por libro).

La guía completa para preparar el equipo, compilar, descargar las voces y usar
la app está en [`docs/WORKFLOW.md`](docs/WORKFLOW.md). El manual de pantallas,
estados, flujos y errores de la interfaz está en
[`docs/GUI.md`](docs/GUI.md).

Requisitos en Linux (Ubuntu/Debian):

```bash
sudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev \
  librsvg2-dev patchelf gstreamer1.0-plugins-good gstreamer1.0-plugins-ugly
```

En Fedora y openSUSE los paquetes se llaman `webkit2gtk4.1-devel`, `gtk3-devel`,
`libsoup3-devel`, `librsvg2-devel` y los plugins de GStreamer
(`gstreamer1-plugins-good` y `gstreamer1-plugins-ugly-free` en Fedora;
`gstreamer-plugins-good` y `gstreamer-plugins-ugly` en openSUSE). En Arch:
`webkit2gtk-4.1`, `gtk3`, `libsoup3`, `librsvg` y `gst-plugins-good`/
`gst-plugins-ugly`.

En Windows 10/11 hace falta Node 20+ y Rust estable. WebView2 viene con
Windows 10/11 modernos; el instalador descarga el bootstrapper oficial si falta.

La compilación del shell se verifica en CI; `./scripts/check.sh` no la incluye
para no exigir esas bibliotecas en el núcleo.

### Generar instaladores

```bash
# Linux: DEB, RPM y AppImage. Windows (Git Bash): NSIS y MSI.
./scripts/build-bundles.sh
```

Los artefactos quedan en `apps/desktop/src-tauri/target/release/bundle/`. Los
tags `v*` ejecutan `.github/workflows/release.yml`, que repite las pruebas y crea
un *draft release* con los cinco formatos. Flatpak todavía no está implementado;
la estrategia está en el ADR 0006.

## Configuración

Precedencia: flags de CLI > variables de entorno `SONOVIA_*` > `sonovia.toml` >
defaults. Copia `sonovia.toml.example` a `sonovia.toml` o revisa `.env.example`.

## Privacidad y límites

El motor predeterminado es Edge TTS, un servicio externo de Microsoft. **El
texto que sintetizas con Edge sale de tu máquina** y se envía por WebSocket a un
endpoint público no oficial; no tiene SLA. Sonovia también incluye un motor de
voz local opcional que funciona sin conexión, nunca cambia de motor por su
cuenta y descarga sus modelos desde la propia app. Consulta
[`docs/WORKFLOW.md`](docs/WORKFLOW.md).

## Documentación

- `docs/WORKFLOW.md`: requisitos, compilación, voces locales, CLI, escritorio y
  pruebas.
- `docs/GUI.md`: pantallas, comportamientos, flujos, estados y errores de la GUI.
- `docs/ARCHITECTURE.md`: módulos, dependencias y contratos.
- `docs/ROADMAP.md`: etapas del producto.
- `docs/decisions/0001-tts-extraction.md`: por qué se extrajo el TTS así.
- `docs/decisions/0002-document-parsing.md`: librerías EPUB/PDF y modelo de
  capítulos.
- `docs/decisions/0003-persistence.md`: SQLite, reanudación y concurrencia.
- `docs/decisions/0004-audio-assembly.md`: manifiesto y posiciones (el
  ensamblado con FFmpeg quedó reemplazado por el ADR 0007).
- `docs/decisions/0005-desktop-player.md`: Tauri, esquema v3 y reproducción.
- `docs/decisions/0006-multiplatform.md`: Linux/Windows, rutas portables,
  WebKitGTK frente a WebView2, CI y distribución.
- `docs/decisions/0007-native-mp3-assembly.md`: unión de tramas MP3 en Rust sin
  FFmpeg.
- `docs/decisions/0008-pdf-chapter-sizing.md`: capítulos de PDF por cantidad de
  texto.

## Licencia

GPL-3.0-or-later. Consulta [`LICENSE`](LICENSE) y
[`docs/LICENSING.md`](docs/LICENSING.md).
