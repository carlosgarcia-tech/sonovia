# ADR 0011 — Terminar o rehacer un capítulo empezado con otra voz

- Estado: aceptado
- Fecha: 2026-12-13
- Etapa: 11

## Contexto

Cada capítulo recuerda el motor y las voces con los que empezó a renderizarse.
Si el usuario cambia de voz a mitad de un capítulo, un render nuevo con la voz
actual no puede continuar sin mezclar motores dentro del mismo capítulo: Edge y
el motor local no comparten muestras, y mezclar dos voces rompe la escucha y la
atribución. Hasta la 0.10.0 el backend respondía `E_RENDER_PROFILE` y el usuario
solo podía volver atrás a mano, sin una forma clara de terminar o reiniciar el
capítulo.

El audio ya validado tiene valor: un capítulo con 8 de 10 fragmentos solo
necesita dos más. Pero también hay casos en los que el usuario prefiere la voz
nueva y acepta perder lo generado.

## Decisión

El render de un capítulo acepta un modo explícito:

- `render_chapter(book_path, chapter, mode)` con
  `mode ∈ {current, finish, restart}`; `current` es el valor por defecto y
  mantiene el comportamiento anterior.
- `current`: reanuda solo si el capítulo pertenece al motor y las voces en uso.
  Si no, falla con `E_RENDER_PROFILE` antes de sintetizar nada.
- `finish`: termina los fragmentos pendientes o fallidos con el motor y las
  voces que el capítulo ya tenía. No borra audio. La app reconstruye el
  sintetizador del motor guardado y la comprobación de
  `bind_profile` sigue siendo la última palabra.
- `restart`: borra únicamente los fragmentos, el perfil y la marca de
  reproducción de ese capítulo dentro de una transacción, y lo renderiza entero
  con la voz actual. No toca otros capítulos ni los MP3 ya ensamblados.
- Cancelar el diálogo no cambia nada: no se envía ningún render.
- La app abre un diálogo con dos opciones y avisos explícitos: conexión para
  terminar con Edge y pérdida del audio de ese capítulo para rehacer. «Terminar
  con la voz anterior» es la opción recomendada y la que recibe el foco.
- Si terminar con la voz local descubre que faltan los modelos, la app ofrece
  la descarga y reintenta la misma operación; nunca cae a Edge por su cuenta.
- Un solo render a la vez: si otra ventana ya está renderizando, el comando
  responde `E_RENDER_BUSY` sin tocar la base.

`restart` reutiliza `reset_chapter` del almacén, que comprueba que el capítulo
existe y borra fragmentos, perfil y marca en una sola transacción. El
ensamblador ya omite capítulos incompletos, así que no hace falta borrar el MP3
anterior: el siguiente ensamblado lo reemplaza.

## Alternativas descartadas

- **Borrar solo los fragmentos pendientes y sintetizar con la voz actual**:
  mezcla dos motores en un mismo capítulo y contradice la regla de no mezclar.
- **Rehacer automáticamente al detectar el cambio de voz**: destruye audio
  válido sin consentimiento y complica la recuperación.
- **Comparar voces en la interfaz y decidir allí**: la webview no conoce el
  perfil real ni puede garantizar que el motor esté disponible; la decisión
  tiene que vivir junto a `bind_profile`.
- **Guardar el audio de voz mixta y marcarlo**: la reproducción y la atribución
  seguirían siendo incorrectas.

## Consecuencias

- El CLI mantiene `current` y no gana opciones interactivas; la elección es de
  la app, que es donde el usuario ve el aviso.
- Cambiar de voz ya no deja capítulos a medias sin salida: siempre se puede
  terminar con la voz anterior o rehacer con la actual.
- `reset_chapter` es la única operación que borra audio de un capítulo y solo se
  ejecuta con `restart`, después de una confirmación visible.
- Terminar con Edge exige conexión y envía el texto pendiente al servicio de
  Microsoft; el diálogo lo dice antes de empezar.
- La app comparte un único hueco de render entre ventanas mediante
  `E_RENDER_BUSY`.
