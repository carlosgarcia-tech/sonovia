# Licencias de terceros

Sonovia se distribuye bajo **GNU General Public License v3.0 o posterior**
(`GPL-3.0-or-later`). El texto completo está en [`LICENSE`](LICENSE).

Este archivo reúne los componentes de terceros, sus licencias y las
atribuciones que deben acompañar a la aplicación y a los binarios. Los textos
de Apache-2.0, LGPL-3.0, LGPL-2.0, CC BY 4.0 y MIT (`siriwave`) están en
[`licenses/`](licenses/); la GPL-3.0 está en [`LICENSE`](LICENSE).

## Motor sin conexión

| Componente | Licencia | Origen | Notas |
| --- | --- | --- | --- |
| `sherpa-onnx` 1.13.8 | Apache-2.0 | <https://github.com/k2-fsa/sherpa-onnx> | Motor de inferencia; enlaza espeak-ng y ONNX Runtime. |
| ONNX Runtime | MIT | <https://github.com/microsoft/onnxruntime> | Incluido en las librerías estáticas de sherpa-onnx. |
| espeak-ng | GPL-3.0-or-later | <https://github.com/espeak-ng/espeak-ng> | Fonemizador y `espeak-ng-data` de las voces Piper. |
| LAME / `mp3lame-encoder` 0.3.0 | LGPL-3.0 (wrapper) / LGPL-2.0 (LAME 4.0) | <https://github.com/DoumanAsh/mp3lame-encoder> | Codificador MP3 de los fragmentos locales. |

Las librerías estáticas de `sherpa-onnx` incluyen además kaldi
(Apache-2.0), kissfft (BSD-3-Clause), piper_phonemize y ssentencepiece
(MIT/Apache-2.0) y componentes de Unicode; sus textos están en el repositorio
de <https://github.com/k2-fsa/sherpa-onnx>. `espeak-ng` y su `ucd` son la parte
GPLv3 del conjunto.

### espeak-ng y la GPL

El motor local enlaza `espeak-ng` estáticamente a través de `sherpa-onnx`. Por
eso Sonovia completa se distribuye bajo GPL-3.0-or-later: quien reciba un
binario puede pedir y redistribuir el código fuente con los mismos derechos. El
código fuente está en <https://github.com/carlosgarcia-tech/sonovia>.

### LAME y la LGPL

`mp3lame-encoder` enlaza LAME 4.0. El wrapper `mp3lame-sys` declara LGPL-3.0 y
el LAME incluido conserva su **LGPL-2.0** original. La LGPL-2.0 permite
convertir la biblioteca a GPL versión 2 o posterior, así que la obra combinada
puede distribuirse bajo GPL-3.0. Además, la LGPL-3.0 del wrapper permite
combinar la biblioteca con Sonovia (GPL-3.0) siempre que se pueda recompilar y
reenlazar con una versión modificada de LAME. El repositorio publica todo el
código y [`docs/WORKFLOW.md`](docs/WORKFLOW.md) explica cómo recompilar;
conserva este aviso y los textos de
[`licenses/LGPL-3.0.txt`](licenses/LGPL-3.0.txt) y
[`licenses/LGPL-2.0.txt`](licenses/LGPL-2.0.txt) al redistribuir un binario.

## Voces locales

Las voces no viajan en el instalador: la app las descarga desde
<https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models> al activar la
voz sin conexión y comprueba el tamaño y el SHA-256 antes de instalarlas. Aun
así, la app muestra su atribución y este archivo la conserva.

### es_MX-claude-high

- **Licencia declarada**: Apache-2.0.
- **Modelo**: VITS de Piper, `csukuangfj/vits-piper-es_MX-claude-high`, incluido
  en <https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models>.
- **Datos**: HirCoir/Piper-TTS-Spanish,
  <https://huggingface.co/spaces/HirCoir/Piper-TTS-Spanish>, Apache-2.0.
- **Tarjeta original**:

  > Model card for claude (high)
  >
  > Language: es_MX (Spanish, Mexico); Speakers: 1; Quality: high;
  > Samplerate: 22,050 Hz
  >
  > Dataset URL: <https://huggingface.co/spaces/HirCoir/Piper-TTS-Spanish>
  >
  > License: apache-2.0

- **Cambios**: ninguno; se usa el modelo publicado tal cual.

### en_US-libritts_r-medium

- **Licencia declarada**: CC BY 4.0.
- **Modelo**: VITS de Piper, `csukuangfj/vits-piper-en_US-libritts_r-medium`,
  incluido en <https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models>.
- **Datos**: LibriTTS-R, <http://www.openslr.org/141/>, CC BY 4.0.
- **Atribución**: LibriTTS-R, CC BY 4.0,
  <https://creativecommons.org/licenses/by/4.0/>.
- **Tarjeta original**:

  > Model card for libritts_r (medium)
  >
  > Language: en_US (English, United States); Speakers: 904; Quality: medium;
  > Samplerate: 22,050 Hz
  >
  > Dataset URL: <http://www.openslr.org/141/>
  >
  > License: CC BY 4.0
  >
  > Training: Fine-tuned from English lessac medium on train-clean-360.

- **Cambios**: ninguno; se usa el modelo publicado tal cual.

> Las tarjetas declaran la licencia de los datos de entrenamiento. No hay una
> declaración separada y explícita para los pesos. Sonovia los usa sin
> modificarlos y atribuye la fuente; si necesitas certeza legal para
> redistribuirlos, consulta al publicador del modelo.

## Voz en línea

**Edge TTS** es un servicio de Microsoft. La licencia GPL de Sonovia cubre el
código de la aplicación, no el servicio ni el texto que se le envía. La voz en
línea requiere internet y la app avisa antes de usarla. Consulta los términos
de Microsoft Edge.

## Dependencias de Rust

La tabla siguiente se genera a partir de `cargo metadata` de los dos
workspaces (raíz y `apps/desktop/src-tauri`). Incluye las dependencias
transitivas de los binarios normales.

Las licencias MIT, BSD, ISC, Zlib, Unicode-3.0 y Unlicense permiten su
inclusión en una obra GPL-3.0. MPL-2.0 (`cssparser`, `selectors` y auxiliares)
también es compatible con GPL-3.0. La única dependencia copyleft además de
espeak-ng es LAME (LGPL-2.0/3.0), ya descrita.

<details>
<summary>Tabla completa (635 componentes)</summary>

| Componente | Versión | Licencia |
| --- | --- | --- |
| `adler2` | 2.0.1 | 0BSD OR MIT OR Apache-2.0 |
| `adobe-cmap-parser` | 0.4.1 | MIT |
| `aes` | 0.8.4 | MIT OR Apache-2.0 |
| `aho-corasick` | 1.1.5 | Unlicense OR MIT |
| `alloc-no-stdlib` | 2.0.4 | BSD-3-Clause |
| `alloc-no-stdlib` | 3.0.0 | BSD-3-Clause |
| `alloc-stdlib` | 0.2.4 | BSD-3-Clause |
| `alloc-stdlib` | 0.3.0 | BSD-3-Clause |
| `android_system_properties` | 0.1.7 | MIT OR Apache-2.0 |
| `anstream` | 1.0.1 | MIT OR Apache-2.0 |
| `anstyle` | 1.0.15 | MIT OR Apache-2.0 |
| `anstyle-parse` | 1.0.1 | MIT OR Apache-2.0 |
| `anstyle-query` | 1.1.6 | MIT OR Apache-2.0 |
| `anstyle-wincon` | 3.0.12 | MIT OR Apache-2.0 |
| `anyhow` | 1.0.105 | MIT OR Apache-2.0 |
| `arbitrary` | 1.5.0 | MIT OR Apache-2.0 |
| `async-compression` | 0.4.54 | MIT OR Apache-2.0 |
| `async-stream` | 0.3.6 | MIT |
| `async-stream-impl` | 0.3.6 | MIT |
| `async-trait` | 0.1.92 | MIT OR Apache-2.0 |
| `atk` | 0.18.2 | MIT |
| `atk-sys` | 0.18.2 | MIT |
| `atomic-waker` | 1.1.2 | Apache-2.0 OR MIT |
| `autocfg` | 1.5.1 | Apache-2.0 OR MIT |
| `base64` | 0.21.7 | MIT OR Apache-2.0 |
| `base64` | 0.22.1 | MIT OR Apache-2.0 |
| `base64` | 0.23.1 | MIT OR Apache-2.0 |
| `bit-set` | 0.8.0 | Apache-2.0 OR MIT |
| `bit-vec` | 0.8.0 | Apache-2.0 OR MIT |
| `bitflags` | 1.3.2 | MIT/Apache-2.0 |
| `bitflags` | 2.13.2 | MIT OR Apache-2.0 |
| `block-buffer` | 0.10.4 | MIT OR Apache-2.0 |
| `block-padding` | 0.3.3 | MIT OR Apache-2.0 |
| `block2` | 0.6.2 | MIT |
| `brotli` | 8.0.4 | BSD-3-Clause AND MIT |
| `brotli` | 9.1.5 | BSD-3-Clause AND MIT |
| `brotli-decompressor` | 5.0.3 | BSD-3-Clause/MIT |
| `brotli-decompressor` | 6.4.2 | BSD-3-Clause/MIT |
| `bs58` | 0.5.1 | MIT/Apache-2.0 |
| `bumpalo` | 3.20.4 | MIT OR Apache-2.0 |
| `bytemuck` | 1.25.2 | Zlib OR Apache-2.0 OR MIT |
| `byteorder` | 1.5.1 | Unlicense OR MIT |
| `bytes` | 1.12.2 | MIT |
| `bzip2` | 0.4.4 | MIT/Apache-2.0 |
| `bzip2` | 0.5.2 | MIT OR Apache-2.0 |
| `bzip2-sys` | 0.1.13+1.0.8 | MIT/Apache-2.0 |
| `cairo-rs` | 0.18.5 | MIT |
| `cairo-sys-rs` | 0.18.2 | MIT |
| `camino` | 1.2.6 | MIT OR Apache-2.0 |
| `cargo-platform` | 0.1.9 | MIT OR Apache-2.0 |
| `cargo_metadata` | 0.19.2 | MIT |
| `cargo_toml` | 0.22.3 | Apache-2.0 OR MIT |
| `cbc` | 0.1.2 | MIT OR Apache-2.0 |
| `cc` | 1.14.0 | MIT OR Apache-2.0 |
| `cesu8` | 1.1.0 | Apache-2.0/MIT |
| `cfb` | 0.7.3 | MIT |
| `cff-parser` | 0.2.0 | MIT OR Apache-2.0 |
| `cfg-expr` | 0.15.8 | MIT OR Apache-2.0 |
| `cfg-if` | 1.0.5 | MIT OR Apache-2.0 |
| `cfg_aliases` | 0.2.2 | MIT |
| `chacha20` | 0.10.2 | MIT OR Apache-2.0 |
| `chrono` | 0.4.46 | MIT OR Apache-2.0 |
| `cipher` | 0.4.4 | MIT OR Apache-2.0 |
| `clap` | 4.6.10 | MIT OR Apache-2.0 |
| `clap_builder` | 4.6.10 | MIT OR Apache-2.0 |
| `clap_derive` | 4.6.9 | MIT OR Apache-2.0 |
| `clap_lex` | 1.1.2 | MIT OR Apache-2.0 |
| `colorchoice` | 1.0.6 | MIT OR Apache-2.0 |
| `combine` | 4.6.10 | MIT |
| `compression-codecs` | 0.4.49 | MIT OR Apache-2.0 |
| `compression-core` | 0.4.34 | MIT OR Apache-2.0 |
| `constant_time_eq` | 0.3.1 | CC0-1.0 OR MIT-0 OR Apache-2.0 |
| `constant_time_eq` | 0.6.2 | CC0-1.0 OR MIT-0 OR Apache-2.0 |
| `convert_case` | 0.4.0 | MIT |
| `cookie` | 0.18.4 | MIT OR Apache-2.0 |
| `core-foundation` | 0.10.1 | MIT OR Apache-2.0 |
| `core-foundation-sys` | 0.8.7 | MIT OR Apache-2.0 |
| `core-graphics` | 0.25.0 | MIT OR Apache-2.0 |
| `core-graphics-types` | 0.2.0 | MIT OR Apache-2.0 |
| `core_detect` | 1.0.0 | MIT/Apache-2.0 |
| `cpufeatures` | 0.2.17 | MIT OR Apache-2.0 |
| `cpufeatures` | 0.3.2 | MIT OR Apache-2.0 |
| `crc` | 3.4.0 | MIT OR Apache-2.0 |
| `crc-catalog` | 2.5.0 | MIT OR Apache-2.0 |
| `crc32fast` | 1.5.6 | MIT OR Apache-2.0 |
| `crossbeam-channel` | 0.5.17 | MIT OR Apache-2.0 |
| `crossbeam-utils` | 0.8.23 | MIT OR Apache-2.0 |
| `crypto-common` | 0.1.7 | MIT OR Apache-2.0 |
| `cssparser` | 0.29.6 | MPL-2.0 |
| `cssparser` | 0.36.0 | MPL-2.0 |
| `cssparser-macros` | 0.6.1 | MPL-2.0 |
| `ctor` | 0.8.0 | Apache-2.0 OR MIT |
| `ctor-proc-macro` | 0.0.7 | Apache-2.0 OR MIT |
| `darling` | 0.24.1 | MIT |
| `darling_core` | 0.24.1 | MIT |
| `darling_macro` | 0.24.1 | MIT |
| `data-encoding` | 2.11.1 | MIT |
| `dbus` | 0.9.12 | Apache-2.0/MIT |
| `deflate64` | 0.1.12 | MIT |
| `deranged` | 0.5.9 | MIT OR Apache-2.0 |
| `derive_arbitrary` | 1.5.0 | MIT OR Apache-2.0 |
| `derive_more` | 0.99.20 | MIT |
| `derive_more` | 2.1.1 | MIT |
| `derive_more-impl` | 2.1.1 | MIT |
| `digest` | 0.10.7 | MIT OR Apache-2.0 |
| `dirs` | 6.0.0 | MIT OR Apache-2.0 |
| `dirs-sys` | 0.5.0 | MIT OR Apache-2.0 |
| `dispatch2` | 0.3.1 | Zlib OR Apache-2.0 OR MIT |
| `displaydoc` | 0.2.7 | MIT OR Apache-2.0 |
| `dlopen2` | 0.8.2 | MIT |
| `dlopen2_derive` | 0.4.3 | MIT |
| `dom_query` | 0.27.0 | MIT |
| `dpi` | 0.1.2 | Apache-2.0 AND MIT |
| `dtoa` | 1.0.11 | MIT OR Apache-2.0 |
| `dtoa-short` | 0.3.5 | MPL-2.0 |
| `dtor` | 0.3.0 | Apache-2.0 OR MIT |
| `dtor-proc-macro` | 0.0.6 | Apache-2.0 OR MIT |
| `dunce` | 1.0.5 | CC0-1.0 OR MIT-0 OR Apache-2.0 |
| `dyn-clone` | 1.0.20 | MIT OR Apache-2.0 |
| `ecb` | 0.1.2 | MIT |
| `edge-tts-rust` | 0.1.7 | MIT |
| `embed-resource` | 3.0.12 | MIT |
| `embed_plist` | 1.2.2 | MIT OR Apache-2.0 |
| `encoding_rs` | 0.8.44 | (Apache-2.0 OR MIT) AND BSD-3-Clause |
| `equivalent` | 1.0.3 | Apache-2.0 OR MIT |
| `erased-serde` | 0.4.11 | MIT OR Apache-2.0 |
| `errno` | 0.3.15 | MIT OR Apache-2.0 |
| `euclid` | 0.20.14 | MIT / Apache-2.0 |
| `fallible-iterator` | 0.3.0 | MIT/Apache-2.0 |
| `fallible-streaming-iterator` | 0.1.9 | MIT/Apache-2.0 |
| `fastrand` | 2.5.0 | Apache-2.0 OR MIT |
| `fdeflate` | 0.3.7 | MIT OR Apache-2.0 |
| `field-offset` | 0.3.6 | MIT OR Apache-2.0 |
| `filetime` | 0.2.30 | MIT/Apache-2.0 |
| `find-msvc-tools` | 0.1.18 | MIT OR Apache-2.0 |
| `flate2` | 1.1.11 | MIT OR Apache-2.0 |
| `fnv` | 1.0.7 | Apache-2.0 / MIT |
| `foldhash` | 0.2.0 | Zlib |
| `foreign-types` | 0.5.0 | MIT/Apache-2.0 |
| `foreign-types-macros` | 0.2.4 | MIT/Apache-2.0 |
| `foreign-types-shared` | 0.3.1 | MIT/Apache-2.0 |
| `form_urlencoded` | 1.2.3 | MIT OR Apache-2.0 |
| `futf` | 0.1.5 | MIT / Apache-2.0 |
| `futures-channel` | 0.3.34 | MIT OR Apache-2.0 |
| `futures-core` | 0.3.34 | MIT OR Apache-2.0 |
| `futures-executor` | 0.3.34 | MIT OR Apache-2.0 |
| `futures-io` | 0.3.34 | MIT OR Apache-2.0 |
| `futures-macro` | 0.3.34 | MIT OR Apache-2.0 |
| `futures-sink` | 0.3.34 | MIT OR Apache-2.0 |
| `futures-task` | 0.3.34 | MIT OR Apache-2.0 |
| `futures-util` | 0.3.34 | MIT OR Apache-2.0 |
| `fxhash` | 0.2.1 | Apache-2.0/MIT |
| `gdk` | 0.18.2 | MIT |
| `gdk-pixbuf` | 0.18.5 | MIT |
| `gdk-pixbuf-sys` | 0.18.0 | MIT |
| `gdk-sys` | 0.18.2 | MIT |
| `gdkwayland-sys` | 0.18.2 | MIT |
| `gdkx11` | 0.18.2 | MIT |
| `gdkx11-sys` | 0.18.2 | MIT |
| `generic-array` | 0.14.7 | MIT |
| `getrandom` | 0.1.16 | MIT OR Apache-2.0 |
| `getrandom` | 0.2.17 | MIT OR Apache-2.0 |
| `getrandom` | 0.3.4 | MIT OR Apache-2.0 |
| `getrandom` | 0.4.4 | MIT OR Apache-2.0 |
| `gio` | 0.18.4 | MIT |
| `gio-sys` | 0.18.1 | MIT |
| `glib` | 0.18.5 | MIT |
| `glib-macros` | 0.18.5 | MIT |
| `glib-sys` | 0.18.1 | MIT |
| `glob` | 0.3.4 | MIT OR Apache-2.0 |
| `gobject-sys` | 0.18.0 | MIT |
| `gtk` | 0.18.2 | MIT |
| `gtk-sys` | 0.18.2 | MIT |
| `gtk3-macros` | 0.18.2 | MIT |
| `h2` | 0.4.21 | MIT |
| `hashbrown` | 0.12.3 | MIT OR Apache-2.0 |
| `hashbrown` | 0.17.2 | MIT OR Apache-2.0 |
| `heck` | 0.4.1 | MIT OR Apache-2.0 |
| `heck` | 0.5.0 | MIT OR Apache-2.0 |
| `hex` | 0.4.3 | MIT OR Apache-2.0 |
| `hmac` | 0.12.1 | MIT OR Apache-2.0 |
| `html5ever` | 0.29.1 | MIT OR Apache-2.0 |
| `html5ever` | 0.38.0 | MIT OR Apache-2.0 |
| `http` | 1.6.0 | MIT OR Apache-2.0 |
| `http-body` | 1.1.0 | MIT |
| `http-body-util` | 0.1.5 | MIT |
| `http-range` | 0.1.6 | MIT |
| `httparse` | 1.10.1 | MIT OR Apache-2.0 |
| `hyper` | 1.13.1 | MIT |
| `hyper-rustls` | 0.27.10 | Apache-2.0 OR ISC OR MIT |
| `hyper-util` | 0.1.22 | MIT |
| `iana-time-zone` | 0.1.65 | MIT OR Apache-2.0 |
| `iana-time-zone-haiku` | 0.1.2 | MIT OR Apache-2.0 |
| `ico` | 0.5.0 | MIT |
| `icu_collections` | 2.4.0 | Unicode-3.0 |
| `icu_locale_core` | 2.4.0 | Unicode-3.0 |
| `icu_normalizer` | 2.4.0 | Unicode-3.0 |
| `icu_normalizer_data` | 2.4.0 | Unicode-3.0 |
| `icu_properties` | 2.4.0 | Unicode-3.0 |
| `icu_properties_data` | 2.4.0 | Unicode-3.0 |
| `icu_provider` | 2.4.0 | Unicode-3.0 |
| `ident_case` | 1.0.1 | MIT/Apache-2.0 |
| `idna` | 1.1.0 | MIT OR Apache-2.0 |
| `idna_adapter` | 1.2.2 | Apache-2.0 OR MIT |
| `indexmap` | 1.9.3 | Apache-2.0 OR MIT |
| `indexmap` | 2.14.2 | Apache-2.0 OR MIT |
| `infer` | 0.19.0 | MIT |
| `inout` | 0.1.4 | MIT OR Apache-2.0 |
| `ipnet` | 2.12.3 | MIT OR Apache-2.0 |
| `is_terminal_polyfill` | 1.70.2 | MIT OR Apache-2.0 |
| `itoa` | 1.0.19 | MIT OR Apache-2.0 |
| `javascriptcore-rs` | 1.1.2 | MIT |
| `javascriptcore-rs-sys` | 1.1.1 | MIT |
| `jiff` | 0.2.46 | Unlicense OR MIT |
| `jiff` | 1.1.1 | Unlicense OR MIT |
| `jiff-core` | 0.1.8 | Unlicense OR MIT |
| `jiff-core` | 1.1.1 | Unlicense OR MIT |
| `jiff-static` | 0.2.46 | Unlicense OR MIT |
| `jiff-static` | 1.1.1 | Unlicense OR MIT |
| `jiff-tzdb` | 0.1.10 | Unlicense OR MIT |
| `jiff-tzdb` | 1.0.0 | Unlicense OR MIT |
| `jiff-tzdb-platform` | 0.1.3 | Unlicense OR MIT |
| `jiff-tzdb-platform` | 1.0.0 | Unlicense OR MIT |
| `jni` | 0.21.1 | MIT/Apache-2.0 |
| `jni-sys` | 0.3.1 | MIT OR Apache-2.0 |
| `jni-sys` | 0.4.1 | MIT OR Apache-2.0 |
| `jni-sys-macros` | 0.4.1 | MIT OR Apache-2.0 |
| `jobserver` | 0.1.35 | MIT OR Apache-2.0 |
| `js-sys` | 0.3.107 | MIT OR Apache-2.0 |
| `json-patch` | 3.0.1 | MIT/Apache-2.0 |
| `jsonptr` | 0.6.3 | MIT OR Apache-2.0 |
| `keyboard-types` | 0.7.0 | MIT OR Apache-2.0 |
| `kuchikiki` | 0.8.8-speedreader | MIT |
| `lazy_static` | 1.5.1 | MIT OR Apache-2.0 |
| `libappindicator` | 0.9.0 | Apache-2.0 OR MIT |
| `libappindicator-sys` | 0.9.0 | Apache-2.0 OR MIT |
| `libc` | 0.2.191 | MIT OR Apache-2.0 |
| `libdbus-sys` | 0.2.7 | Apache-2.0/MIT |
| `libloading` | 0.7.4 | ISC |
| `libredox` | 0.1.25 | MIT |
| `libsqlite3-sys` | 0.38.2 | MIT |
| `linux-raw-sys` | 0.12.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| `litemap` | 0.8.3 | Unicode-3.0 |
| `lock_api` | 0.4.14 | MIT OR Apache-2.0 |
| `log` | 0.4.35 | MIT OR Apache-2.0 |
| `lopdf` | 0.42.0 | MIT |
| `lru-slab` | 0.1.3 | MIT OR Apache-2.0 OR Zlib |
| `lzma-rs` | 0.3.0 | MIT |
| `lzma-sys` | 0.1.20 | MIT/Apache-2.0 |
| `mac` | 0.1.1 | MIT/Apache-2.0 |
| `markup5ever` | 0.14.1 | MIT OR Apache-2.0 |
| `markup5ever` | 0.38.0 | MIT OR Apache-2.0 |
| `match_token` | 0.1.0 | MIT OR Apache-2.0 |
| `matchers` | 0.2.0 | MIT |
| `matches` | 0.1.10 | MIT |
| `md-5` | 0.10.6 | MIT OR Apache-2.0 |
| `memchr` | 2.8.4 | Unlicense OR MIT |
| `memoffset` | 0.9.1 | MIT |
| `mime` | 0.3.18 | MIT OR Apache-2.0 |
| `miniz_oxide` | 0.8.9 | MIT OR Zlib OR Apache-2.0 |
| `miniz_oxide` | 0.9.1 | MIT OR Zlib OR Apache-2.0 |
| `mio` | 1.2.6 | MIT |
| `mp3lame-encoder` | 0.3.0 | LGPL-3.0 |
| `mp3lame-sys` | 0.2.0 | LGPL-3.0 |
| `muda` | 0.19.3 | Apache-2.0 OR MIT |
| `multiversion_no_op` | 1.0.0 | Apache-2.0 OR MIT |
| `ndk` | 0.9.0 | MIT OR Apache-2.0 |
| `ndk-sys` | 0.6.0+11769913 | MIT OR Apache-2.0 |
| `new_debug_unreachable` | 1.0.6 | MIT |
| `nix` | 0.32.0 | MIT |
| `nodrop` | 0.1.14 | MIT/Apache-2.0 |
| `nom` | 8.0.0 | MIT |
| `nu-ansi-term` | 0.50.3 | MIT |
| `num-conv` | 0.2.2 | MIT OR Apache-2.0 |
| `num-traits` | 0.2.19 | MIT OR Apache-2.0 |
| `num_enum` | 0.7.6 | BSD-3-Clause OR MIT OR Apache-2.0 |
| `num_enum_derive` | 0.7.6 | BSD-3-Clause OR MIT OR Apache-2.0 |
| `objc2` | 0.6.5 | MIT |
| `objc2-app-kit` | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| `objc2-cloud-kit` | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| `objc2-core-data` | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| `objc2-core-foundation` | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| `objc2-core-graphics` | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| `objc2-core-image` | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| `objc2-core-location` | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| `objc2-core-text` | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| `objc2-encode` | 4.1.0 | MIT |
| `objc2-exception-helper` | 0.1.1 | Zlib OR Apache-2.0 OR MIT |
| `objc2-foundation` | 0.3.2 | MIT |
| `objc2-io-surface` | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| `objc2-quartz-core` | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| `objc2-ui-kit` | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| `objc2-user-notifications` | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| `objc2-web-kit` | 0.3.2 | Zlib OR Apache-2.0 OR MIT |
| `once_cell` | 1.21.4 | MIT OR Apache-2.0 |
| `once_cell_polyfill` | 1.70.2 | MIT OR Apache-2.0 |
| `option-ext` | 0.2.0 | MPL-2.0 |
| `pango` | 0.18.3 | MIT |
| `pango-sys` | 0.18.0 | MIT |
| `parking_lot` | 0.12.5 | MIT OR Apache-2.0 |
| `parking_lot_core` | 0.9.12 | MIT OR Apache-2.0 |
| `pbkdf2` | 0.12.2 | MIT OR Apache-2.0 |
| `pdf-extract` | 0.12.1 | MIT |
| `percent-encoding` | 2.3.2 | MIT OR Apache-2.0 |
| `phf` | 0.10.1 | MIT |
| `phf` | 0.11.3 | MIT |
| `phf` | 0.13.1 | MIT |
| `phf` | 0.8.0 | MIT |
| `phf_codegen` | 0.11.3 | MIT |
| `phf_codegen` | 0.13.1 | MIT |
| `phf_codegen` | 0.8.0 | MIT |
| `phf_generator` | 0.10.0 | MIT |
| `phf_generator` | 0.11.3 | MIT |
| `phf_generator` | 0.13.1 | MIT |
| `phf_generator` | 0.8.0 | MIT |
| `phf_macros` | 0.10.0 | MIT |
| `phf_macros` | 0.13.1 | MIT |
| `phf_shared` | 0.10.0 | MIT |
| `phf_shared` | 0.11.3 | MIT |
| `phf_shared` | 0.13.1 | MIT |
| `phf_shared` | 0.8.0 | MIT |
| `pin-project-lite` | 0.2.19 | Apache-2.0 OR MIT |
| `pkg-config` | 0.3.34 | MIT OR Apache-2.0 |
| `plist` | 1.10.5 | MIT |
| `png` | 0.17.16 | MIT OR Apache-2.0 |
| `png` | 0.18.1 | MIT OR Apache-2.0 |
| `pom` | 1.1.0 | MIT |
| `portable-atomic` | 1.15.0 | Apache-2.0 OR MIT |
| `portable-atomic-util` | 0.2.8 | Apache-2.0 OR MIT |
| `postscript` | 0.14.1 | Apache-2.0/MIT |
| `potential_utf` | 0.1.6 | Unicode-3.0 |
| `powerfmt` | 0.2.1 | MIT OR Apache-2.0 |
| `ppv-lite86` | 0.2.21 | MIT OR Apache-2.0 |
| `precomputed-hash` | 0.1.1 | MIT |
| `proc-macro-crate` | 1.3.1 | MIT OR Apache-2.0 |
| `proc-macro-crate` | 2.0.2 | MIT OR Apache-2.0 |
| `proc-macro-crate` | 3.5.0 | MIT OR Apache-2.0 |
| `proc-macro-error` | 1.0.4 | MIT OR Apache-2.0 |
| `proc-macro-error-attr` | 1.0.4 | MIT OR Apache-2.0 |
| `proc-macro-hack` | 0.5.20+deprecated | MIT OR Apache-2.0 |
| `proc-macro2` | 1.0.107 | MIT OR Apache-2.0 |
| `quick-xml` | 0.42.0 | MIT |
| `quinn` | 0.11.12 | MIT OR Apache-2.0 |
| `quinn-proto` | 0.11.19 | MIT OR Apache-2.0 |
| `quinn-udp` | 0.5.16 | MIT OR Apache-2.0 |
| `quote` | 1.0.47 | MIT OR Apache-2.0 |
| `r-efi` | 5.3.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later |
| `r-efi` | 7.2.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later |
| `rand` | 0.10.5 | MIT OR Apache-2.0 |
| `rand` | 0.7.3 | MIT OR Apache-2.0 |
| `rand` | 0.8.8 | MIT OR Apache-2.0 |
| `rand` | 0.9.5 | MIT OR Apache-2.0 |
| `rand_chacha` | 0.2.2 | MIT OR Apache-2.0 |
| `rand_chacha` | 0.3.1 | MIT OR Apache-2.0 |
| `rand_chacha` | 0.9.0 | MIT OR Apache-2.0 |
| `rand_core` | 0.10.1 | MIT OR Apache-2.0 |
| `rand_core` | 0.5.1 | MIT OR Apache-2.0 |
| `rand_core` | 0.6.4 | MIT OR Apache-2.0 |
| `rand_core` | 0.9.5 | MIT OR Apache-2.0 |
| `rand_hc` | 0.2.0 | MIT/Apache-2.0 |
| `rand_pcg` | 0.10.3 | MIT OR Apache-2.0 |
| `rand_pcg` | 0.2.1 | MIT OR Apache-2.0 |
| `rangemap` | 1.9.0 | MIT/Apache-2.0 |
| `raw-window-handle` | 0.6.2 | MIT OR Apache-2.0 OR Zlib |
| `rbook` | 0.7.13 | Apache-2.0 |
| `redox_syscall` | 0.5.18 | MIT |
| `redox_users` | 0.5.3 | MIT |
| `ref-cast` | 1.0.27 | MIT OR Apache-2.0 |
| `ref-cast-impl` | 1.0.27 | MIT OR Apache-2.0 |
| `regex` | 1.13.2 | MIT OR Apache-2.0 |
| `regex-automata` | 0.4.19 | MIT OR Apache-2.0 |
| `regex-syntax` | 0.8.12 | MIT OR Apache-2.0 |
| `reqwest` | 0.12.28 | MIT OR Apache-2.0 |
| `reqwest` | 0.13.5 | MIT OR Apache-2.0 |
| `rfd` | 0.16.1 | MIT |
| `ring` | 0.17.14 | Apache-2.0 AND ISC |
| `rusqlite` | 0.40.2 | MIT |
| `rustc-hash` | 2.1.4 | Apache-2.0 OR MIT |
| `rustc_version` | 0.4.1 | MIT OR Apache-2.0 |
| `rustix` | 1.1.6 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| `rustls` | 0.23.49 | Apache-2.0 OR ISC OR MIT |
| `rustls-pki-types` | 1.16.0 | MIT OR Apache-2.0 |
| `rustls-webpki` | 0.103.17 | ISC |
| `rustversion` | 1.0.23 | MIT OR Apache-2.0 |
| `ryu` | 1.0.23 | Apache-2.0 OR BSL-1.0 |
| `same-file` | 1.0.6 | Unlicense/MIT |
| `schemars` | 0.8.22 | MIT |
| `schemars` | 0.9.0 | MIT |
| `schemars` | 1.2.3 | MIT |
| `schemars_derive` | 0.8.22 | MIT |
| `scopeguard` | 1.2.0 | MIT OR Apache-2.0 |
| `selectors` | 0.24.0 | MPL-2.0 |
| `selectors` | 0.36.1 | MPL-2.0 |
| `semver` | 1.0.28 | MIT OR Apache-2.0 |
| `serde` | 1.0.230 | MIT OR Apache-2.0 |
| `serde-untagged` | 0.1.9 | MIT OR Apache-2.0 |
| `serde_core` | 1.0.230 | MIT OR Apache-2.0 |
| `serde_derive` | 1.0.230 | MIT OR Apache-2.0 |
| `serde_derive_internals` | 0.29.1 | MIT OR Apache-2.0 |
| `serde_json` | 1.0.157 | MIT OR Apache-2.0 |
| `serde_repr` | 0.1.21 | MIT OR Apache-2.0 |
| `serde_spanned` | 0.6.9 | MIT OR Apache-2.0 |
| `serde_spanned` | 1.1.3 | MIT OR Apache-2.0 |
| `serde_urlencoded` | 0.7.1 | MIT/Apache-2.0 |
| `serde_with` | 3.25.0 | MIT OR Apache-2.0 |
| `serde_with_macros` | 3.25.0 | MIT OR Apache-2.0 |
| `serialize-to-javascript` | 0.1.2 | MIT OR Apache-2.0 |
| `serialize-to-javascript-impl` | 0.1.2 | MIT OR Apache-2.0 |
| `servo_arc` | 0.2.0 | MIT OR Apache-2.0 |
| `servo_arc` | 0.4.3 | MIT OR Apache-2.0 |
| `sha1` | 0.10.7 | MIT OR Apache-2.0 |
| `sha2` | 0.10.9 | MIT OR Apache-2.0 |
| `sharded-slab` | 0.1.7 | MIT |
| `sherpa-onnx` | 1.13.8 | Apache-2.0 |
| `sherpa-onnx-sys` | 1.13.8 | Apache-2.0 |
| `shlex` | 2.0.1 | MIT OR Apache-2.0 |
| `simd-adler32` | 0.3.10 | MIT |
| `simdutf8` | 0.1.5 | MIT OR Apache-2.0 |
| `siphasher` | 0.3.11 | MIT/Apache-2.0 |
| `siphasher` | 1.0.5 | MIT OR Apache-2.0 |
| `slab` | 0.4.12 | MIT |
| `smallvec` | 1.16.6 | MIT OR Apache-2.0 |
| `socket2` | 0.6.6 | MIT OR Apache-2.0 |
| `socket2` | 0.6.7 | MIT OR Apache-2.0 |
| `softbuffer` | 0.4.8 | MIT OR Apache-2.0 |
| `soup3` | 0.5.0 | MIT |
| `soup3-sys` | 0.5.0 | MIT |
| `stable_deref_trait` | 1.2.1 | MIT OR Apache-2.0 |
| `string_cache` | 0.8.9 | MIT OR Apache-2.0 |
| `string_cache` | 0.9.0 | MIT OR Apache-2.0 |
| `string_cache_codegen` | 0.5.4 | MIT OR Apache-2.0 |
| `string_cache_codegen` | 0.6.1 | MIT OR Apache-2.0 |
| `stringprep` | 0.1.5 | MIT/Apache-2.0 |
| `strsim` | 0.11.1 | MIT |
| `subtle` | 2.6.1 | BSD-3-Clause |
| `swift-rs` | 1.0.9 | MIT OR Apache-2.0 |
| `syn` | 1.0.109 | MIT OR Apache-2.0 |
| `syn` | 2.0.119 | MIT OR Apache-2.0 |
| `syn` | 3.0.10 | MIT OR Apache-2.0 |
| `sync_wrapper` | 1.0.3 | Apache-2.0 |
| `synstructure` | 0.14.0 | MIT |
| `system-deps` | 6.2.2 | MIT OR Apache-2.0 |
| `tao` | 0.35.3 | Apache-2.0 |
| `tao-macros` | 0.1.4 | MIT OR Apache-2.0 |
| `tar` | 0.4.46 | MIT OR Apache-2.0 |
| `target-lexicon` | 0.12.16 | Apache-2.0 WITH LLVM-exception |
| `tauri` | 2.11.6 | Apache-2.0 OR MIT |
| `tauri-build` | 2.6.3 | Apache-2.0 OR MIT |
| `tauri-codegen` | 2.6.3 | Apache-2.0 OR MIT |
| `tauri-macros` | 2.6.3 | Apache-2.0 OR MIT |
| `tauri-plugin` | 2.4.0 | Apache-2.0 OR MIT |
| `tauri-plugin-dialog` | 2.6.0 | Apache-2.0 OR MIT |
| `tauri-plugin-fs` | 2.4.5 | Apache-2.0 OR MIT |
| `tauri-runtime` | 2.11.3 | Apache-2.0 OR MIT |
| `tauri-runtime-wry` | 2.11.4 | Apache-2.0 OR MIT |
| `tauri-utils` | 2.9.3 | Apache-2.0 OR MIT |
| `tauri-winres` | 0.3.7 | MIT |
| `tempfile` | 3.27.0 | MIT OR Apache-2.0 |
| `tendril` | 0.4.3 | MIT/Apache-2.0 |
| `tendril` | 0.5.1 | MIT OR Apache-2.0 |
| `thiserror` | 1.0.69 | MIT OR Apache-2.0 |
| `thiserror` | 2.0.21 | MIT OR Apache-2.0 |
| `thiserror-impl` | 1.0.69 | MIT OR Apache-2.0 |
| `thiserror-impl` | 2.0.21 | MIT OR Apache-2.0 |
| `thread_local` | 1.1.10 | MIT OR Apache-2.0 |
| `time` | 0.3.55 | MIT OR Apache-2.0 |
| `time-core` | 0.1.9 | MIT OR Apache-2.0 |
| `time-macros` | 0.2.32 | MIT OR Apache-2.0 |
| `tinystr` | 0.8.5 | Unicode-3.0 |
| `tinyvec` | 1.13.3 | Zlib OR Apache-2.0 OR MIT |
| `tokio` | 1.54.1 | MIT |
| `tokio` | 1.54.2 | MIT |
| `tokio-macros` | 2.7.2 | MIT |
| `tokio-rustls` | 0.26.6 | MIT OR Apache-2.0 |
| `tokio-tungstenite` | 0.28.0 | MIT |
| `tokio-util` | 0.7.20 | MIT |
| `toml` | 0.8.2 | MIT OR Apache-2.0 |
| `toml` | 0.9.12+spec-1.1.0 | MIT OR Apache-2.0 |
| `toml` | 1.2.3+spec-1.1.0 | MIT OR Apache-2.0 |
| `toml_datetime` | 0.6.3 | MIT OR Apache-2.0 |
| `toml_datetime` | 0.7.5+spec-1.1.0 | MIT OR Apache-2.0 |
| `toml_datetime` | 1.1.3+spec-1.1.0 | MIT OR Apache-2.0 |
| `toml_edit` | 0.19.15 | MIT OR Apache-2.0 |
| `toml_edit` | 0.20.2 | MIT OR Apache-2.0 |
| `toml_edit` | 0.25.21+spec-1.1.0 | MIT OR Apache-2.0 |
| `toml_parser` | 1.1.7+spec-1.1.0 | MIT OR Apache-2.0 |
| `toml_writer` | 1.2.0+spec-1.1.0 | MIT OR Apache-2.0 |
| `tower` | 0.5.3 | MIT |
| `tower-http` | 0.6.11 | MIT |
| `tower-layer` | 0.3.3 | MIT |
| `tower-service` | 0.3.3 | MIT |
| `tracing` | 0.1.44 | MIT |
| `tracing-attributes` | 0.1.32 | MIT |
| `tracing-core` | 0.1.37 | MIT |
| `tracing-log` | 0.2.0 | MIT |
| `tracing-subscriber` | 0.3.23 | MIT |
| `tray-icon` | 0.24.2 | MIT OR Apache-2.0 |
| `try-lock` | 0.2.5 | MIT |
| `ttf-parser` | 0.25.1 | MIT OR Apache-2.0 |
| `tungstenite` | 0.28.0 | MIT OR Apache-2.0 |
| `type1-encoding-parser` | 0.1.1 | MIT |
| `typed-path` | 0.13.0 | MIT OR Apache-2.0 |
| `typeid` | 1.0.3 | MIT OR Apache-2.0 |
| `typenum` | 1.20.1 | MIT OR Apache-2.0 |
| `unic-char-property` | 0.9.0 | MIT/Apache-2.0 |
| `unic-char-range` | 0.9.0 | MIT/Apache-2.0 |
| `unic-common` | 0.9.0 | MIT/Apache-2.0 |
| `unic-ucd-ident` | 0.9.0 | MIT/Apache-2.0 |
| `unic-ucd-version` | 0.9.0 | MIT/Apache-2.0 |
| `unicode-bidi` | 0.3.18 | MIT OR Apache-2.0 |
| `unicode-ident` | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| `unicode-normalization` | 0.1.26 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| `unicode-properties` | 0.1.5 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| `unicode-segmentation` | 1.14.0 | MIT OR Apache-2.0 |
| `untrusted` | 0.9.0 | ISC |
| `ureq` | 2.12.1 | MIT OR Apache-2.0 |
| `url` | 2.5.9 | MIT OR Apache-2.0 |
| `urlpattern` | 0.3.0 | MIT |
| `utf-8` | 0.7.6 | MIT OR Apache-2.0 |
| `utf8_iter` | 1.1.0 | Apache-2.0 OR MIT |
| `utf8parse` | 0.2.2 | Apache-2.0 OR MIT |
| `utf_types` | 1.0.0 | Apache-2.0 OR MIT |
| `uuid` | 1.29.3 | Apache-2.0 OR MIT |
| `valuable` | 0.1.1 | MIT |
| `vcpkg` | 0.2.15 | MIT/Apache-2.0 |
| `version-compare` | 0.2.1 | MIT |
| `version_check` | 0.9.5 | MIT/Apache-2.0 |
| `vswhom` | 0.1.0 | MIT |
| `vswhom-sys` | 0.1.3 | MIT |
| `walkdir` | 2.5.1 | Unlicense/MIT |
| `want` | 0.3.2 | MIT |
| `wasi` | 0.11.1+wasi-snapshot-preview1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| `wasi` | 0.9.0+wasi-snapshot-preview1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| `wasip2` | 1.0.4+wasi-0.2.12 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| `wasm-bindgen` | 0.2.130 | MIT OR Apache-2.0 |
| `wasm-bindgen-futures` | 0.4.80 | MIT OR Apache-2.0 |
| `wasm-bindgen-macro` | 0.2.130 | MIT OR Apache-2.0 |
| `wasm-bindgen-macro-support` | 0.2.130 | MIT OR Apache-2.0 |
| `wasm-bindgen-shared` | 0.2.130 | MIT OR Apache-2.0 |
| `wasm-streams` | 0.5.0 | MIT OR Apache-2.0 |
| `web-sys` | 0.3.107 | MIT OR Apache-2.0 |
| `web-time` | 1.1.0 | MIT OR Apache-2.0 |
| `web_atoms` | 0.2.6 | MIT OR Apache-2.0 |
| `webkit2gtk` | 2.0.2 | MIT |
| `webkit2gtk-sys` | 2.0.2 | MIT |
| `webpki-roots` | 0.26.11 | CDLA-Permissive-2.0 |
| `webpki-roots` | 1.0.12 | CDLA-Permissive-2.0 |
| `webview2-com` | 0.38.2 | MIT |
| `webview2-com-macros` | 0.8.1 | MIT |
| `webview2-com-sys` | 0.38.2 | MIT |
| `weezl` | 0.1.12 | MIT OR Apache-2.0 |
| `winapi` | 0.3.9 | MIT/Apache-2.0 |
| `winapi-i686-pc-windows-gnu` | 0.4.0 | MIT/Apache-2.0 |
| `winapi-util` | 0.1.11 | Unlicense OR MIT |
| `winapi-x86_64-pc-windows-gnu` | 0.4.0 | MIT/Apache-2.0 |
| `window-vibrancy` | 0.6.0 | Apache-2.0 OR MIT |
| `windows` | 0.61.3 | MIT OR Apache-2.0 |
| `windows-collections` | 0.2.0 | MIT OR Apache-2.0 |
| `windows-core` | 0.61.2 | MIT OR Apache-2.0 |
| `windows-core` | 0.62.2 | MIT OR Apache-2.0 |
| `windows-future` | 0.2.1 | MIT OR Apache-2.0 |
| `windows-implement` | 0.60.2 | MIT OR Apache-2.0 |
| `windows-interface` | 0.59.3 | MIT OR Apache-2.0 |
| `windows-link` | 0.1.3 | MIT OR Apache-2.0 |
| `windows-link` | 0.101.0 | MIT OR Apache-2.0 |
| `windows-link` | 0.2.1 | MIT OR Apache-2.0 |
| `windows-numerics` | 0.2.0 | MIT OR Apache-2.0 |
| `windows-result` | 0.3.4 | MIT OR Apache-2.0 |
| `windows-result` | 0.4.1 | MIT OR Apache-2.0 |
| `windows-strings` | 0.4.2 | MIT OR Apache-2.0 |
| `windows-strings` | 0.5.1 | MIT OR Apache-2.0 |
| `windows-sys` | 0.101.0 | MIT OR Apache-2.0 |
| `windows-sys` | 0.45.0 | MIT OR Apache-2.0 |
| `windows-sys` | 0.52.0 | MIT OR Apache-2.0 |
| `windows-sys` | 0.59.0 | MIT OR Apache-2.0 |
| `windows-sys` | 0.60.2 | MIT OR Apache-2.0 |
| `windows-sys` | 0.61.2 | MIT OR Apache-2.0 |
| `windows-targets` | 0.42.2 | MIT OR Apache-2.0 |
| `windows-targets` | 0.52.6 | MIT OR Apache-2.0 |
| `windows-targets` | 0.53.5 | MIT OR Apache-2.0 |
| `windows-threading` | 0.1.0 | MIT OR Apache-2.0 |
| `windows-version` | 0.1.7 | MIT OR Apache-2.0 |
| `windows_aarch64_gnullvm` | 0.42.2 | MIT OR Apache-2.0 |
| `windows_aarch64_gnullvm` | 0.52.6 | MIT OR Apache-2.0 |
| `windows_aarch64_gnullvm` | 0.53.1 | MIT OR Apache-2.0 |
| `windows_aarch64_msvc` | 0.42.2 | MIT OR Apache-2.0 |
| `windows_aarch64_msvc` | 0.52.6 | MIT OR Apache-2.0 |
| `windows_aarch64_msvc` | 0.53.1 | MIT OR Apache-2.0 |
| `windows_i686_gnu` | 0.42.2 | MIT OR Apache-2.0 |
| `windows_i686_gnu` | 0.52.6 | MIT OR Apache-2.0 |
| `windows_i686_gnu` | 0.53.1 | MIT OR Apache-2.0 |
| `windows_i686_gnullvm` | 0.52.6 | MIT OR Apache-2.0 |
| `windows_i686_gnullvm` | 0.53.1 | MIT OR Apache-2.0 |
| `windows_i686_msvc` | 0.42.2 | MIT OR Apache-2.0 |
| `windows_i686_msvc` | 0.52.6 | MIT OR Apache-2.0 |
| `windows_i686_msvc` | 0.53.1 | MIT OR Apache-2.0 |
| `windows_x86_64_gnu` | 0.42.2 | MIT OR Apache-2.0 |
| `windows_x86_64_gnu` | 0.52.6 | MIT OR Apache-2.0 |
| `windows_x86_64_gnu` | 0.53.1 | MIT OR Apache-2.0 |
| `windows_x86_64_gnullvm` | 0.42.2 | MIT OR Apache-2.0 |
| `windows_x86_64_gnullvm` | 0.52.6 | MIT OR Apache-2.0 |
| `windows_x86_64_gnullvm` | 0.53.1 | MIT OR Apache-2.0 |
| `windows_x86_64_msvc` | 0.42.2 | MIT OR Apache-2.0 |
| `windows_x86_64_msvc` | 0.52.6 | MIT OR Apache-2.0 |
| `windows_x86_64_msvc` | 0.53.1 | MIT OR Apache-2.0 |
| `winnow` | 0.5.40 | MIT |
| `winnow` | 0.7.15 | MIT |
| `winnow` | 1.0.5 | MIT |
| `winreg` | 0.56.0 | MIT |
| `wit-bindgen` | 0.57.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| `writeable` | 0.6.4 | Unicode-3.0 |
| `wry` | 0.55.1 | Apache-2.0 OR MIT |
| `x11` | 2.21.0 | MIT |
| `x11-dl` | 2.21.0 | MIT |
| `xattr` | 1.7.0 | MIT OR Apache-2.0 |
| `xz2` | 0.1.7 | MIT/Apache-2.0 |
| `yoke` | 0.8.4 | Unicode-3.0 |
| `yoke-derive` | 0.8.4 | Unicode-3.0 |
| `zerocopy` | 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT |
| `zerocopy-derive` | 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT |
| `zerofrom` | 0.1.8 | Unicode-3.0 |
| `zerofrom-derive` | 0.1.8 | Unicode-3.0 |
| `zeroize` | 1.9.2 | Apache-2.0 OR MIT |
| `zeroize_derive` | 1.5.0 | Apache-2.0 OR MIT |
| `zerotrie` | 0.2.5 | Unicode-3.0 |
| `zerovec` | 0.11.9 | Unicode-3.0 |
| `zerovec-derive` | 0.11.7 | Unicode-3.0 |
| `zip` | 2.6.1 | MIT |
| `zip` | 9.9.0 | MIT |
| `zlib-rs` | 0.6.9 | Zlib |
| `zmij` | 1.0.23 | MIT |
| `zopfli` | 0.8.4 | Apache-2.0 |
| `zstd` | 0.13.6 | BSD-3-Clause |
| `zstd-safe` | 7.4.2 | BSD-3-Clause |
| `zstd-sys` | 2.2.0+zstd.1.6.0 | BSD-3-Clause AND BSD-2-Clause |

</details>

## Dependencias del frontend

<details>
<summary>Tabla completa (50 componentes)</summary>

| Componente | Versión | Licencia |
| --- | --- | --- |
| `@esbuild/linux-x64` | 0.28.2 | MIT |
| `@fontsource/bricolage-grotesque` | 5.3.2 | OFL-1.1 |
| `@fontsource/cinzel` | 5.3.1 | OFL-1.1 |
| `@fontsource/figtree` | 5.3.1 | OFL-1.1 |
| `@fontsource/jetbrains-mono` | 5.3.1 | OFL-1.1 |
| `@fontsource/rajdhani` | 5.3.1 | OFL-1.1 |
| `@fontsource/roboto-slab` | 5.3.1 | Apache-2.0 |
| `@fontsource/unifrakturcook` | 5.3.1 | OFL-1.1 |
| `@jridgewell/resolve-uri` | 3.1.3 | MIT |
| `@jridgewell/sourcemap-codec` | 1.6.0 | MIT |
| `@jridgewell/trace-mapping` | 0.3.31 | MIT |
| `@playwright/test` | 1.66.0 | Apache-2.0 |
| `@rollup/rollup-linux-x64-gnu` | 4.70.2 | MIT |
| `@tauri-apps/api` | 2.11.0 | Apache-2.0 OR MIT |
| `@tauri-apps/cli` | 2.11.5 | Apache-2.0 OR MIT |
| `@tauri-apps/cli-linux-x64-gnu` | 2.11.5 | Apache-2.0 OR MIT |
| `@tauri-apps/plugin-dialog` | 2.6.0 | MIT OR Apache-2.0 |
| `@types/chai` | 5.2.3 | MIT |
| `@types/deep-eql` | 4.0.2 | MIT |
| `@types/estree` | 1.0.11 | MIT |
| `@types/node` | 26.6.12 | MIT |
| `@vitest/mocker` | 5.1.2 | MIT |
| `@vitest/spy` | 5.1.2 | MIT |
| `assertion-error` | 2.0.1 | MIT |
| `chai` | 6.3.0 | MIT |
| `es-module-lexer` | 2.3.2 | MIT |
| `esbuild` | 0.28.2 | MIT |
| `estree-walker` | 3.0.3 | MIT |
| `expect-type` | 1.4.0 | Apache-2.0 |
| `fdir` | 6.5.0 | MIT |
| `magic-string` | 1.4.5 | MIT |
| `nanoid` | 3.3.20 | MIT |
| `obug` | 3.0.0 | MIT |
| `picocolors` | 1.1.1 | ISC |
| `picomatch` | 4.0.7 | MIT |
| `playwright` | 1.66.0 | Apache-2.0 |
| `playwright-core` | 1.66.0 | Apache-2.0 |
| `postcss` | 8.5.35 | MIT |
| `rollup` | 4.70.2 | MIT |
| `siriwave` | 2.4.0 | MIT |
| `source-map-js` | 1.3.0 | BSD-3-Clause |
| `std-env` | 4.3.0 | MIT |
| `tinybench` | 6.2.5 | MIT |
| `tinyexec` | 1.5.1 | MIT |
| `tinyglobby` | 0.2.17 | MIT |
| `typescript` | 5.9.3 | Apache-2.0 |
| `undici-types` | 8.9.0 | MIT |
| `vite` | 7.3.8 | MIT |
| `vitest` | 5.1.2 | MIT |
| `why-is-node-running` | 3.2.1 | MIT |

</details>

### Interfaz y tipografías empaquetadas

La onda del reproductor usa `siriwave` 2.4.0 (MIT,
<https://github.com/kopiro/siriwave>); su texto completo y el aviso de copyright
de Flavio Maria De Stefano están en
[`licenses/MIT-siriwave.txt`](licenses/MIT-siriwave.txt). Las tipografías se empaquetan con
`@fontsource` para que la app funcione sin conexión y sin depender de Google
Fonts: Bricolage Grotesque, Cinzel, Figtree, JetBrains Mono, Rajdhani y
UnifrakturCook bajo SIL Open Font License 1.1; Roboto Slab bajo Apache-2.0. El
texto de la OFL-1.1 acompaña a cada paquete en `node_modules/@fontsource/*` y
el aviso MIT de `siriwave` en su paquete de npm.

Tauri se distribuye bajo MIT o Apache-2.0. En Windows, la app usa el runtime
WebView2 que proporciona el sistema, sujeto a los términos de Microsoft.

## Cómo regenerar

Desde la raíz del repositorio:

```sh
cargo metadata --format-version 1 --all-features > /tmp/sonovia-root.json
cd apps/desktop/src-tauri
cargo metadata --format-version 1 --all-features > /tmp/sonovia-desktop.json
```

Las tablas de arriba se obtuvieron de esos dos archivos y de
`apps/desktop/node_modules/*/package.json`. Vuelve a generarlas cuando cambien
las dependencias y revisa que no aparezca ninguna licencia incompatible con
GPL-3.0.

## Avisos de copyright

Cada dependencia conserva sus propios avisos de copyright en el código fuente
publicado por su proyecto. Al redistribuir Sonovia, conserva `LICENSE`,
`THIRD_PARTY_LICENSES.md` y el directorio `licenses/` junto al binario o en el
mismo medio de distribución.
