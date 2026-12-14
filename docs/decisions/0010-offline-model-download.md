# ADR 0010 — Descarga de las voces sin conexión desde la app

- Estado: aceptado
- Fecha: 2026-12-13
- Etapa: 10

## Contexto

El motor local necesita dos voces Piper: `es_MX-claude-high` (67,2 MB) y
`en_US-libritts_r-medium` (82,0 MB). Entre las dos suman unos 149 MB
comprimidas, más el espacio descomprimido. Incluirlas en el instalador
multiplicaría su tamaño, obligaría a redistribuir los modelos con cada build y
haría que Windows, Linux y los paquetes DEB/RPM/AppImage cargaran con datos que
muchos usuarios nunca activan.

Hasta la 0.10.0 el usuario tenía que descargar los `.tar.bz2` a mano y copiar
`model.onnx`, `tokens.txt` y `espeak-ng-data/` a `models/<voz>/`. Funciona, pero
es la principal barrera para usar la voz sin conexión.

## Decisión

La app descarga, verifica e instala las voces al activar «Sin conexión (CPU)».

- La lógica vive en un crate nuevo, `sonovia-models`; la GUI solo invoca los
  comandos `model_status`, `download_models` y `cancel_model_download`.
- El catálogo fija URL, tamaño exacto y SHA-256 de cada archivo. El paquete
  oficial no publica digests, así que se calculan una vez y se revisan al
  actualizar un modelo.
- La descarga es bloqueante (`ureq`) y corre en `spawn_blocking`; el avance
  viaja a la webview por `tauri::ipc::Channel<ModelProgress>` con una fase
  explícita (descarga, verificación, descompresión, instalación, completada).
- La cancelación es un `AtomicBool` que se consulta entre bloques y entre
  entradas del tar; el comando responde `E_MODEL_CANCELLED`.
- Cada paquete se escribe en `models/.downloads/`, se verifica, se descomprime
  en un directorio temporal y solo entonces se mueve a `models/<voz>/` con un
  `rename` que aparta la versión anterior. El staging se borra siempre, también
  al fallar o cancelar, y las rutas que escapan del staging se rechazan.
- Una voz solo cuenta como instalada si existen `model.onnx` no vacío,
  `tokens.txt` y un `espeak-ng-data/` con contenido; así una descarga truncada
  nunca pasa la comprobación.
- Si un paquete no trae `espeak-ng-data`, se copia del de la otra voz ya
  instalada, sin anidar la carpeta al reinstalar.
- Tras una instalación correcta, el sintetizador local se reconstruye si el
  motor guardado es el local. Ningún fallo cambia el motor ni cae a Edge.

## Alternativas descartadas

- **Incluir los modelos en el instalador**: +149 MB por plataforma, licencias y
  atribuciones dentro del binario y builds más lentas.
- **Descargar en segundo plano al arrancar**: consume datos y disco sin que el
  usuario lo haya pedido y complica el primer inicio.
- **Descargar sin verificar el digest**: un archivo truncado o alterado
  quedaría instalado como válido.
- **Instalar directamente en `models/<voz>/`**: una descarga interrumpida
  dejaría una voz a medias que el motor podría intentar cargar.

## Consecuencias

- La primera activación de la voz local necesita conexión a GitHub. La app
  muestra el tamaño antes de empezar y permite cancelar.
- Actualizar una voz exige cambiar URL, tamaño, SHA-256 y, si cambia el
  empaquetado, los nombres de archivo del catálogo.
- El crate se prueba con un servidor HTTP local y archivos `.tar.bz2`
  generados en el momento; la descarga real queda como `#[ignore]` para no
  depender de la red en CI.
- `docs/WORKFLOW.md` documenta la descarga para la app y la colocación manual
  para la CLI, que no descarga modelos.
