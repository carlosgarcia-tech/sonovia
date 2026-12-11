# ADR 0003 — SQLite, reanudación y concurrencia

- Estado: aceptado
- Fecha: 2026-12-11

## Contexto

La Etapa 3 debía convertir un capítulo en fragmentos sintetizados de forma
incremental y reanudable. El synth de un libro es caro y falla por fragmentos:
red, timeouts, límites del servicio. Volver a empezar tras un corte no era
aceptable, y el estado debía sobrevivir al cierre del proceso.

Requisitos concretos:

- Libros, capítulos y fragmentos con estado por fragmento.
- Reanudar sin volver a sintetizar fragmentos ya validados.
- Concurrencia configurable sin corromper el estado.
- Persistencia incremental: cada fragmento validado queda guardado.
- Dominio libre de infraestructura.
- Benchmarks de memoria y tiempo.
- Mantener el MSRV en Rust 1.88.

## Decisión

### SQLite embebido con `rusqlite 0.40`

Se eligió SQLite por ser un solo archivo, transaccional, sin servidor y con
inspección externa sencilla. `rusqlite` se fija en **0.40** con
`default-features = false, features = ["bundled"]`:

- `bundled` compila SQLite dentro del binario: no depende de la versión del
  sistema ni de `libsqlite3-dev`.
- `rusqlite 0.41+` exige Rust 1.89; 0.40 conserva el MSRV 1.88 del workspace.
- El costo es un tiempo de compilación algo mayor, aceptable para el producto.

### El dominio define el contrato

`sonovia-domain` declara `AudiobookStore`, identificadores opacos, estados y
registros. `sonovia-persistence` es el único crate que conoce SQL. La aplicación
trabaja contra el trait, así que un cambio de motor no toca reglas de negocio y
las pruebas pueden usar una implementación en memoria si hace falta.

### Estados y reanudación

Cada fragmento tiene un estado explícito:

```
pending → synthesizing → validated
                     ↘ failed → synthesizing (mientras queden intentos)
```

- `sync_fragments` inserta los fragmentos que faltan sin tocar los existentes.
  Un fragmento `validated` conserva su audio y no se vuelve a sintetizar.
- Si el texto del capítulo cambia, `upsert_chapter` borra los fragmentos
  anteriores. `sync_fragments` también detecta un cambio de textos y hace lo
  mismo, aunque el llamador no haya actualizado el capítulo: reutilizar audio de
  otro origen sería un error silencioso.
- `reset_interrupted` devuelve a `pending` los fragmentos que quedaron en
  `synthesizing` tras un corte. El intento ya se contó; no se regala.
- `claim_fragment` es un `UPDATE` condicional sobre `state` y `attempts`. Dos
  procesos no pueden sintetizar el mismo fragmento, y el límite de intentos se
  respeta entre ejecuciones.

### Concurrencia

Una sola conexión detrás de un `Mutex<Connection>` con WAL. SQLite ya serializa
escritores; añadir un pool no aportaría paralelismo real y sí complejidad. La
concurrencia que importa es la de las llamadas de red, que viven en un
`tokio::task::JoinSet` acotado por `RenderConfig::concurrency`.

Cada worker reclama un fragmento antes de llamar al motor y guarda el resultado
en cuanto termina, así que un corte deja como máximo los fragmentos en vuelo
como `synthesizing`.

### Fallos por fragmento

Un error de síntesis marca el fragmento como `failed` con su código
(`E_SYNTH`, `E_NETWORK`, ...) y el resto del capítulo continúa. El reintento
ocurre en la siguiente ejecución mientras queden intentos. `RenderReport`
expone total, ya validados, nuevos y fallidos para que la CLI y la futura GUI
puedan mostrar progreso real.

## Consecuencias

- La base es un archivo SQLite normal; el esquema lleva `user_version` y un
  build más nuevo se rechaza en lugar de corromper datos.
- El audio se guarda por fragmento (`BLOB`). Un capítulo de 10 000 fragmentos de
  1 KiB ocupa ~10 MiB; el benchmark mide el costo real.
- El ensamblado MP3, la cola de capítulos y la reproducción siguen fuera de
  alcance; esta etapa deja el estado listo para ellos.
- El límite de MSRV obliga a vigilar las actualizaciones de `rusqlite`. Subirlo
  será una decisión aparte, no un efecto colateral de `cargo update`.
- El lock por mutex implica que las escrituras se serializan; es correcto para
  un monolito local y suficiente para la concurrencia de red prevista.
