# Componentes y referencias de terceros

[English (principal)](THIRD_PARTY_NOTICES.md) · **Español**

El código de este laboratorio independiente se publica bajo la licencia [MIT](LICENSE). Esto no concede una nueva licencia a programas, datos, documentación, marcas o recursos multimedia de terceros, ni implica afiliación o respaldo. El laboratorio es exclusivamente de investigación (Regtest local y pruebas sintéticas), no un servicio en producción ni financiero.

## Dependencias de ejecución, obtenidas por separado

- Bitcoin Core 32.1: [árbol de la versión original](https://github.com/bitcoin/bitcoin/tree/v32.1) · [MIT COPYING](https://github.com/bitcoin/bitcoin/blob/v32.1/COPYING).
- Lightning Network Daemon v0.21.8-beta: [árbol de la versión original](https://github.com/lightningnetwork/lnd/tree/v0.21.8-beta) · [LICENSE](https://github.com/lightningnetwork/lnd/blob/v0.21.8-beta/LICENSE).
- El laboratorio utiliza la imagen comunitaria Docker de Bitcoin, no una distribución oficial de Bitcoin Core: [receta de la imagen 32.1](https://github.com/willcl-ark/bitcoin-core-docker/blob/master/32.1/Dockerfile). La imagen LND se obtiene por separado de su editor; consulta la licencia de esa versión y los avisos específicos de la imagen antes de redistribuirla.
- coincurve 21.0.0: [MIT OR Apache-2.0 y NOTICE de artefactos compilados](https://github.com/ofek/coincurve/blob/v21.0.0/NOTICE), incluidos los avisos separados de CFFI y libsecp256k1.
- qrcode 8.2: [LICENSE original de tipo BSD](https://github.com/lincolnloop/python-qrcode/blob/v8.2/LICENSE).
- colorama 0.4.6 (solo Windows): [LICENSE original de tipo BSD](https://github.com/tartley/colorama/blob/0.4.6/LICENSE.txt).

Las versiones fijadas de Python figuran en [requirements-commerce.txt](requirements-commerce.txt).

## Inventario de dependencias directas de Rust

La revisión documental del 30 de diciembre de 2026 examinó los 21 manifiestos Cargo de la rama principal. La tabla siguiente identifica las dependencias directas que se obtienen por separado; no es un inventario completo de dependencias transitivas ni una declaración de que todos los paquetes o sus combinaciones tengan autorización para redistribuirse. Respeta las licencias y avisos que se distribuyen con cada paquete, incluido el código nativo y las dependencias transitivas.

| Dependencia directa | Fuente y licencia declarada |
| --- | --- |
| [rust-bitcoin 0.32.103](https://crates.io/crates/bitcoin/0.32.103) | CC0-1.0; los enlaces y la biblioteca nativa de secp256k1 conservan sus licencias. |
| [serde_json 1.0.157](https://crates.io/crates/serde_json/1.0.157) | MIT OR Apache-2.0. |
| [serde_core 1.0.230](https://github.com/serde-rs/serde/blob/v1.0.230/serde_core/Cargo.toml) | MIT OR Apache-2.0 (metadatos de la etiqueta). |
| [rand 0.8.8](https://docs.rs/crate/rand/0.8.8) | Textos de licencia MIT y Apache-2.0; consulta la documentación de la versión. |
| [nostr 0.44.8](https://github.com/nostr-net/rust-nostr/blob/master/LICENSE) | MIT en origen; aviso de la versión empaquetada exacta pendiente de verificar. |
| [sha2 0.10.9](https://docs.rs/crate/sha2/0.10.9) | MIT OR Apache-2.0 (documentación de la versión). |
| [chacha20poly1305 0.10.1](https://docs.rs/crate/chacha20poly1305/0.10.1) | MIT OR Apache-2.0 (documentación de la versión). |
| [futures-executor 0.3.31](https://github.com/rust-lang/futures-rs/blob/0.3.31/futures-executor/Cargo.toml) | MIT OR Apache-2.0 (metadatos de la etiqueta). |
| [hex 0.4.3](https://docs.rs/crate/hex/0.4.3) | MIT OR Apache-2.0 (documentación de la versión). |
| [tokio 1.55.0](https://docs.rs/crate/tokio/1.55.0) | MIT (documentación de la versión). |
| [tokio-tungstenite 0.26.2](https://github.com/snapview/tokio-tungstenite/blob/v0.26.2/Cargo.toml) | MIT (metadatos de la etiqueta). |
| [futures-util 0.3.34](https://docs.rs/crate/futures-util/0.3.34) | MIT OR Apache-2.0 (documentación de la versión). |

Las versiones de tokio y futures-util proceden del [archivo de dependencias bloqueadas del experimento wire](experiments/satsisquorum-wire/Cargo.lock), ya que su manifiesto utiliza intervalos de versiones. No se descargaron artefactos de paquetes en esta revisión documental; queda pendiente verificar el aviso de la versión empaquetada exacta de nostr 0.44.8. Antes de distribuir un binario o contenedor, revisa los archivos de dependencias resueltas, los avisos y licencias incluidos y el contenido de las imágenes de esa compilación.

## Especificaciones de protocolos, referencias de investigación y datos de prueba

- [Bitcoin Improvement Proposals (BIP)](https://github.com/bitcoin/bips): cada propuesta tiene sus propias condiciones de licencia. El subconjunto público de vectores de verificación de BIP340, de mensajes de 32 bytes, procede de [test-vectors.csv](https://github.com/bitcoin/bips/blob/master/bip-0340/test-vectors.csv). [BIP340](https://github.com/bitcoin/bips/blob/master/bip-0340.mediawiki) atribuye la autoría a Pieter Wuille, Jonas Nick y Tim Ruffing y distingue la licencia del documento (BSD-2-Clause) de la del código (BSD-2-Clause OR MIT OR CC0-1.0). El laboratorio utiliza el subconjunto de vectores públicos bajo la opción de licencia del código CC0-1.0 documentada anteriormente, sin claves secretas ni aleatoriedad auxiliar.
- [Especificaciones BOLT de Lightning](https://github.com/lightning/bolts/blob/master/README.md): CC-BY-4.0 según el README original. Son distintas del software LND.
- [NIP de Nostr](https://github.com/nostr-protocol/nips/blob/6de9d2415411fbaf8f6fa808eb0332d643392479/README.md#license): el README fijado establece que los NIP son de dominio público. Las especificaciones del protocolo Nostr y la implementación en Rust son fuentes distintas.
- [Fuentes de investigación fijadas y licencias (EN)](docs/upstreams.md): Polar (MIT), especificaciones DLC (CC-BY-4.0), RoboSats (AGPL-3.0). Son referencias, no código de terceros incorporado, empaquetado ni dependencias de ejecución. Respeta cada licencia y atribución original.
- Los demás datos sintéticos de las transcripciones se generaron localmente para este laboratorio; no contienen claves privadas, fondos reales, datos personales ni contenido de relés públicos.

## Evidencias visuales, recursos multimedia y tipografías

- [Procedencia e interpretación de los diagramas (EN)](assets/diagrams/README.md) vincula las figuras con las afirmaciones de la investigación, las especificaciones originales y las evidencias fechadas. Los diagramas generales traducidos conservan las mismas afirmaciones y limitaciones, no representan resultados nuevos.
- El [avatar](assets/branding/SatsIsfactory-avatar.svg), el [banner](assets/branding/SatsIsfactory-banner.svg) y el [banner de perfil](assets/branding/SatsIsfactory-profile-banner.svg) utilizan formas y texto SVG autocontenidos como elementos gráficos del proyecto. Los diseños examinados presentan guiños visuales a Bitcoin, no una afirmación de respaldo.
- Las tres imágenes de demostración en [n02-synthetic-preview](assets/diagrams/n02-synthetic-preview/) están documentadas como copias explicativas de recursos multimedia sintéticos locales. Consulta la [documentación original del experimento (EN)](docs/satsisquorum-n02-redaction.md).
- [Información legal de FFmpeg](https://ffmpeg.org/legal.html), [licencia de ImageMagick](https://imagemagick.org/license/) y [licencia de DejaVu Fonts](https://dejavu-fonts.github.io/License.html) son las fuentes originales de las herramientas multimedia y tipografías obtenidas por separado. Deben comprobarse las opciones reales de compilación y los derechos de redistribución de cualquier binario incluido o tipografía incrustada.
- Las [presentaciones históricas (EN)](docs/presentation/README.md) conservan su alcance fechado. Los recursos gráficos adicionales `assets/branding/cooking.png` y `assets/social/satsisfactory-nostr-2026-12-26.png`, y los archivos binarios de las presentaciones (incluidas las tipografías o recursos multimedia incrustados), no han recibido una verificación independiente de los permisos de redistribución por terceros en esta revisión. Falta verificar los registros completos de su procedencia y sus derechos; la licencia MIT del repositorio no constituye esa autorización.

En esta revisión de atribuciones no se realizaron experimentos, pagos, servicios de red ni recursos nuevos. No es una certificación de cumplimiento legal.
