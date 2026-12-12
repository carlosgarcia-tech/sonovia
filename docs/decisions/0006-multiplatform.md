# ADR 0006 — Soporte multiplataforma y distribución

- Estado: aceptado (las referencias a FFmpeg quedan superadas por el ADR 0007)
- Fecha: 2026-12-11
- Etapa: 6

> **Actualización (ADR 0007):** el ensamblado es ahora Rust puro, así que la
> lista `concat`, `SONOVIA_FFMPEG`/`SONOVIA_FFPROBE` y la dependencia `ffmpeg`
> del DEB ya no existen. El resto del ADR sigue vigente.

## Contexto

La Etapa 5 entregó la app de escritorio sobre Linux con Tauri 2, pero el
objetivo del producto incluye Linux (openSUSE, Ubuntu, Debian, Fedora, Arch y
otras distribuciones compatibles) y Windows 10/11 x86_64. Antes de empaquetar
nada hacía falta auditar qué partes del código y de la cadena de compilación
impedían compilar o funcionar fuera de Linux.

La auditoría encontró tres bloqueos reales de código y varios de distribución:

1. `std::fs::canonicalize` devuelve en Windows una ruta *verbatim*
   (`\\?\C:\Libros\a.epub`). Esa forma se guardaba en SQLite y se mostraba en la
   interfaz, así que la base de datos dependía del sistema que importó el libro.
2. La lista `concat` de FFmpeg se construía reemplazando `\` por `/` en el
   texto. En Windows funciona para rutas con letra de unidad, pero no para UNC,
   y en Unix rompía nombres de archivo que contienen una barra invertida.
3. El shell no tenía `icon.ico`, obligatorio para los recursos de Windows y para
   los instaladores NSIS/MSI.
4. Las pruebas de proceso de `sonovia-audio` usaban scripts `sh`, así que en
   Windows no se ejecutaban.

El resto del núcleo (dominio, texto, documentos, TTS, persistencia, aplicación y
audio) no usa APIs específicas de sistema: solo `std`, `tokio` y procesos
externos resueltos por nombre. La lógica de negocio no necesitó cambios.

### Auditoría de dependencias

| Dependencia | Uso | Riesgo multiplataforma |
| --- | --- | --- |
| `rusqlite` con `bundled` | SQLite | Ninguno: SQLite se compila con la app |
| `rbook`, `pdf-extract`, `lopdf`, `quick-xml`, `zip` | EPUB/PDF | Rust puro, sin bibliotecas del sistema |
| `edge-tts-rust` y `tokio-tungstenite` | TTS | Red, sin APIs de sistema operativo |
| `tokio` | Async y procesos | Portable |
| `tauri` + WebKitGTK/WebView2 | Shell | Diferencias acotadas al webview |
| `ffmpeg`/`ffprobe` | Ensamblado MP3 | Binario externo en ambas plataformas |
| `tempfile` | Directorios temporales | Portable |

Ningún crate de dominio o aplicación enlaza GTK, WebKit, Win32 ni frameworks de
interfaz. `unsafe_code = "forbid"` se mantiene en el workspace y en el shell.

## Decisiones

### 1. Un solo producto y una sola lógica

Se mantiene un único frontend HTML/CSS/JavaScript (TypeScript + Vite), un único
backend Rust y Tauri 2 como contenedor. Las capas de dominio y aplicación siguen
sin conocer Tauri, rutas de instalación ni APIs de sistema. Las adaptaciones
multiplataforma viven en:

- `sonovia-application::paths`: normalización de rutas canónicas.
- `sonovia-audio`: formato de la lista `concat` de FFmpeg.
- `apps/desktop`: iconos, configuración de empaquetado y diferencias del
  webview.
- CI y scripts de distribución.

### 2. Rutas portables en la base de datos

`application::paths::canonicalize` quita el prefijo verbatim de Windows cuando
es seguro:

- `\\?\C:\...` → `C:\...`
- `\\?\UNC\server\share\...` → `\\server\share\...`
- Las rutas de dispositivo (`\\?\Volume{...}`) y las que superan 240 caracteres
  conservan el prefijo para no perder acceso a rutas largas.

Se usa en CLI, GUI y pruebas, de modo que un libro importado en Linux y otro en
Windows nunca comparten una representación distinta por el solo hecho de
canonicalizar. La comparación del manifiesto con el libro sigue siendo textual:
ambos valores provienen de la misma canonicalización.

### 3. FFmpeg recibe rutas con `/`

La lista `concat` normaliza separadores a `/` reconstruyendo la ruta por
componentes. En Windows convierte `C:\...` en `C:/...`, UNC en
`//server/share/...` y elimina el prefijo verbatim. En Unix no toca las barras
invertidas que forman parte legítima de un nombre. Las comillas simples se
escapan con la forma `'\''` que entiende FFmpeg.

Las pruebas de proceso de `sonovia-audio` usan *examples* de Cargo
(`fake_ffmpeg`, `fake_ffprobe`, `fake_ffmpeg_failing`) en lugar de scripts de
shell. `cargo test` los compila y el test los localiza subiendo por los
directorios del *target*, así que la misma prueba corre en Linux y Windows. Las
pruebas del binario CLI compilan un ejecutable mínimo con `rustc` para no
depender de las *examples* de otro crate cuando se ejecuta un solo paquete.

### 4. Diferencias entre WebKitGTK y WebView2

| Tema | Linux (WebKitGTK 4.1) | Windows (WebView2) |
| --- | --- | --- |
| Motor | WebKitGTK + GStreamer | Chromium + Media Foundation |
| MP3 | Requiere plugins de GStreamer | Soportado por el sistema |
| URL del protocolo `asset` | `asset://localhost/...` | `http://asset.localhost/...` |
| Runtime | Paquete del sistema | WebView2 (incluido en Windows 10/11 modernos) |
| Instalador | DEB/RPM/AppImage | NSIS/MSI |

El frontend usa `convertFileSrc` y no construye URLs a mano. La CSP autoriza
`asset:` y `http://asset.localhost` para imagen y audio, por lo que la misma
configuración sirve en ambos motores. El protocolo `asset` se sigue autorizando
solo para archivos de capítulo existentes, nunca para directorios completos.

En Linux, el audio depende de GStreamer: el paquete DEB declara
`gstreamer1.0-plugins-good` y `gstreamer1.0-plugins-ugly`, y el AppImage habilita
`bundleMediaFramework` para incluir los plugins. Los paquetes RPM no declaran
nombres de dependencia porque Fedora y openSUSE los publican con nombres
distintos; se documentan en el README. Windows no necesita plugins adicionales.

### 5. FFmpeg y Edge TTS son dependencias externas

- **FFmpeg/ffprobe**: se invocan por nombre (`ffmpeg`, `ffprobe`) y se pueden
  sobrescribir con `SONOVIA_FFMPEG` y `SONOVIA_FFPROBE`. El DEB declara
  `ffmpeg`; en Windows, openSUSE, Fedora y Arch el usuario debe instalarlo
  (winget/choco, repositorio de la distribución o binario estático).
- **Edge TTS**: usa la red y no depende del sistema operativo. No se envía audio,
  solo texto, y la librería está aislada detrás del trait `TtsEngine`.

No se incluye FFmpeg dentro de los artefactos en esta etapa: hacerlo obliga a
decidir licencia (GPL frente a LGPL), tamaño y actualizaciones de seguridad. Se
documenta como trabajo futuro y el adaptador ya permite apuntar a un binario
propio.

### 6. Distribución

| Plataforma | Artefacto | Estado |
| --- | --- | --- |
| Linux | DEB | Construido en CI |
| Linux | RPM | Construido en CI |
| Linux | AppImage | Construido en CI |
| Windows | NSIS `.exe` | Construido en CI |
| Windows | MSI `.msi` | Construido en CI |
| Linux | Flatpak | Estrategia documentada; no implementado |

Los artefactos Linux se construyen en `ubuntu-22.04` (glibc 2.35) para que
funcionen en Debian 12, Ubuntu 22.04 y distribuciones más nuevas. Construir en
`ubuntu-latest` (24.04) elevaría el requisito de glibc y rompería esos sistemas.

Flatpak queda fuera de esta etapa porque el sandbox necesita un manifiesto, un
runtime y acceso a archivos mediante portales, no el selector GTK actual.
Publicarlo sin probarlo sería un artefacto falso.

Estrategia prevista para Flatpak: manifiesto `flatpak-builder` sobre un runtime
que incluya WebKitGTK 4.1 y GStreamer (por ejemplo `org.gnome.Platform`),
compilación desde el tarball del release y publicación en Flathub. El bloqueo
real es el acceso a archivos: hay que usar el portal
`org.freedesktop.portal.FileChooser` (o el soporte de portales de Tauri) antes
de publicar; el diálogo GTK actual no puede abrir rutas arbitrarias dentro del
sandbox. No se envía un manifiesto sin probarlo.

Arch Linux puede consumir el AppImage o compilar desde el código; un `PKGBUILD`
de AUR es trabajo futuro, no un artefacto de esta etapa.

### 7. CI/CD

- `check`: matriz Ubuntu + Windows para formato, compilación, Clippy y pruebas
  del núcleo.
- `desktop-shell`: matriz Ubuntu + Windows con Rust 1.90 (MSRV del shell).
- `desktop-frontend`: build, Vitest y Playwright en Ubuntu.
- `desktop-bundles`: en Pull Requests, construye y sube los instaladores de
  Linux y Windows para verificar el empaquetado antes de mergear.
- `release`: en tags `v*`, repite pruebas y genera un *draft release* con los
  cinco formatos. El mantenedor revisa y publica.

El *draft* evita publicar un artefacto roto y permite firmarlo antes de
distribuirlo. No hay firma de código todavía: Windows SmartScreen puede advertir
y el MSI no está firmado.

## Consecuencias

- La lógica de negocio no se duplicó ni se ramificó por sistema operativo.
- Las rutas guardadas usan la representación nativa legible y no arrastran
  prefijos internos de Windows.
- El empaquetado se verifica en cada PR, no solo en el release.
- Nuevas limitaciones conscientes: sin Flatpak, sin firma de código, sin FFmpeg
  embebido y sin pruebas manuales en Windows más allá de CI.
- Las distribuciones sin los plugins de GStreamer pueden reproducir sin audio;
  el README indica el paquete necesario y el AppImage los incluye.

## Alternativas descartadas

- **Duplicar frontend o backend por sistema**: viola el objetivo de un único
  producto y multiplica los errores.
- **Guardar la ruta verbatim en SQLite**: portable en la práctica solo mientras
  el libro no cambie de sistema, e ilegible en la interfaz.
- **Construir en `ubuntu-latest`**: artefactos que no arrancan en Debian 12.
- **Emitir Flatpak sin probarlo**: artefacto que aparenta soporte y falla al
  abrir archivos.
- **Incluir FFmpeg en el binario ahora**: decisión de licencia y mantenimiento
  que no corresponde tomar sin confirmación explícita.
