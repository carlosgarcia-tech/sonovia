# 0005 — App de escritorio y reproducción

## Contexto

Las etapas 1 a 4 producen fragmentos validados, capítulos MP3 y un
`manifest.json`, pero no existe una forma de escucharlos. La etapa 5 añade una
app de escritorio que importa, renderiza, ensambla, reproduce y reanuda.

La posición guardada en la etapa 4 era `fragment_index + offset_ms`, una medida
del render. El reproductor, en cambio, trabaja sobre el MP3 del capítulo; para
reanudar necesitaría sumar duraciones de fragmentos y aun así el offset podía
caer fuera del fragmento. Mantener ese modelo habría dejado una reanudación
frágil.

## Decisión

1. **Tauri 2 como shell.** El núcleo sigue en Rust y la interfaz usa HTML, CSS y
   TypeScript sin framework. La app se limita a invocar comandos; no reimplementa
   síntesis, ensamblado ni persistencia.
2. **`src-tauri` fuera del workspace raíz.** El shell enlaza GTK y WebKit, que
   no son necesarios para el resto del proyecto. `scripts/check.sh` sigue sin
   exigirlos y CI compila el shell en un job dedicado con las dependencias del
   sistema.
3. **Dependencias fijadas y MSRV propio.** `tauri 2.11.6`,
   `tauri-build 2.6.3` y `tauri-plugin-dialog 2.6.0` se fijan con `=` en
   `Cargo.lock` para evitar saltos silenciosos. Las crates `tauri-*`
   transitivas se fijan en `Cargo.lock` a la versión publicada junto a
   `tauri 2.11.6`: sus rangos aceptan versiones (runtime 2.12, utils 2.10,
   macros 2.7) que ya exigen un `tauri` más nuevo y no compilan contra 2.11.6.
   Por eso se actualizan en bloque y nunca por separado. El shell requiere Rust
   1.90 por dependencias transitivas de Tauri; el workspace del núcleo mantiene
   su MSRV de Rust 1.88 porque no enlaza GTK/WebKit.
4. **Posición por tiempo de capítulo.** `PlaybackPosition` pasa a
   `{ position_ms }` y el esquema SQLite sube a v3. La migración v2→v3 suma las
   duraciones de los fragmentos anteriores y su offset. Si falta alguna duración
   previa, la marca se reinicia a 0 en lugar de inventar una posición.
5. **El CLI cambia de contrato.** `progress --position-ms` sustituye a
   `--fragment`/`--offset-ms` y el JSON pasa a `position_ms`. Es un cambio
   incompatible deliberado en una versión 0.x sin usuarios externos.
6. **Un directorio por libro.** `assemble_book` escribe un único
   `manifest.json`, así que dos libros no pueden compartir carpeta. La GUI deriva
   `<slug>-<hash FNV-1a>` del nombre y la ruta del libro, de forma estable.
7. **Audio servido solo desde archivos aprobados.** El protocolo `asset` se
   habilita y cada archivo de capítulo existente se autoriza con
   `allow_file`; el directorio entero no se expone. Los nombres del manifiesto se
   validan contra separadores, rutas absolutas y extensión distinta de `.mp3`.
8. **Pruebas de interfaz sin Tauri.** Vitest cubre la lógica pura y Playwright
   ejecuta los flujos contra Vite con un backend en memoria que solo se carga en
   desarrollo (`?mock=1`). El build de producción no incluye ese módulo.

## Consecuencias

- La app no se puede ejecutar en un equipo sin GTK/WebKit; CI y un contenedor
  con las dependencias cubren la compilación.
- El empaquetado (`bundle`) queda desactivado en esta etapa: se entrega la app
  ejecutable, no instaladores firmados.
- La reproducción es por capítulo; no hay cola continua ni un MP3 único del
  libro.
- El usuario puede seguir usando el CLI con la misma base de datos, pero debe
  cambiar sus scripts de `progress`.
- La migración v3 conserva todas las marcas conocidas y documenta la única
  degradación posible (duración desconocida) en lugar de fallar la apertura.
