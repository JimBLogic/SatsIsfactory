# Fuentes fijadas y licencias

Fecha de revisión de metadata y referencias: 2026-12-22. Las referencias fijadas son enlaces reproducibles; no se incluyen como submódulos ni dependencias de ejecución. Las licencias y derechos originales se conservan.

| Ruta | Commit | Uso |
|---|---|---|
| `upstream/polar` | [`69edccd2a7a7`](https://github.com/jamaljsr/polar/commit/69edccd2a7a7880416c5743f877bbeba2a50ba38) | MIT · release v4.0.0 · herramienta operativa |
| `upstream/nips` | [`6de9d2415411`](https://github.com/nostr-protocol/nips/commit/6de9d2415411fbaf8f6fa808eb0332d643392479) | NIP-13, NIP-17 y NIP-99 · especificaciones para diseño, no ejecutables |
| `upstream/dlcspecs` | [`9cd9148938c6`](https://github.com/discreetlogcontracts/dlcspecs/commit/9cd9148938c616690c79d99ec6f330e213c246c5) | CC-BY-4.0 · borrador de especificaciones DLC, no certificación |
| `upstream/robosats` | [`3073bddac8db`](https://github.com/RoboSats/robosats/commit/3073bddac8dbbec7fa1fb4f0b31505aad6532457) | AGPL-3.0 · referencia de depósitos y disputas; no integrar ni desplegar sin revisar licencia |

- No descargar las referencias para ejecutar el laboratorio. Polar se usa mediante el instalador oficial; su fuente queda disponible para entender y depurar. Las especificaciones se consultan antes de diseñar. RoboSats es referencia técnica AGPL, no dependencia de ejecución ni base reutilizada sin revisión de licencia.
- Nostr: consultar la licencia/atribución concreta de cada contribución antes de distribuir material derivado.
- DLC: el snapshot es antiguo y sus especificaciones son de investigación; no se presenta como una implementación validada.
- [Polar MCP](https://github.com/jamaljsr/polar-mcp) puede ser interesante para controlar el laboratorio desde agentes. No está conectado ni autorizado: antes habría que revisar herramientas, permisos, exposición de nodos y requerir únicamente Regtest local. No instalar ahora.
- [Documentación de Lightning Labs](https://docs.lightning.engineering/lightning-network-tools/taproot-assets/polar) y [manual de Polar](https://github.com/jamaljsr/polar/blob/v4.0.0/README.md).
- [Bisq: garantías](https://bisq.wiki/Security_deposit/) y [riesgo de árbitros](https://bisq.wiki/arbitration/).
- [Kleros: arbitraje](https://docs.kleros.io/concepts/dispute-resolution) y [PBFT, Castro y Liskov](https://pdos.lcs.mit.edu/6.824/papers/castro-practicalbft.pdf).

Para actualizar un pin, comprobar upstream, licencia, advisories, compatibilidad y las pruebas del laboratorio antes de cambiarlo. Nunca utilizar automáticamente `latest` en entornos reproducibles.
