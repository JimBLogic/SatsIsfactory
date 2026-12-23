# CypherLab Gateway v2 — dos operadores, un contrato portable

**Experimento local exclusivamente autocontenido.** No crea bots, cuentas, relays ni transacciones; no solicita claves ni tokens. Los importes se expresan exclusivamente en satoshis. Reutiliza las firmas BIP340 reales de `scripts/commerce.py` (coincurve/libsecp256k1). Los eventos son del proyecto local experimental, no un NIP registrado ni una integración Nostr/Telegram operativa.

## 1. Prueba rápida en Windows

Desde la raíz del repo, con Python 3.12 o 3.13:

```powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install --only-binary=:all: -r requirements-commerce.txt
.\.venv\Scripts\python.exe -m unittest discover -s tests -p test_gateway_v2.py -v

.\.venv\Scripts\python.exe scripts/gateway_v2.py demo --amount-sat 50000000 --scenario cooperative --out gateway-coop-01
.\.venv\Scripts\python.exe scripts/gateway_v2.py demo --amount-sat 50000000 --scenario dispute --operator a --out gateway-dispute-01
.\.venv\Scripts\python.exe scripts/gateway_v2.py demo --trade-kind btc-exchange --scenario received --interactive --out gateway-btc-01
```

En Linux/macOS, sustituir el ejecutable por `python3` de un entorno virtual con las dependencias del fichero.

La demo imprime el precio, estado y ruta al JSON firmado, y muestra la clave pública hexadecimal del operador seleccionado y el checkpoint final. El parámetro `--interactive` ofrece únicamente elegir 1 o 2, sin entrada de identidad real. Los demás argumentos usan sólo datos sintéticos. Se crea un directorio nuevo bajo `results/`, nunca se sobreescribe.

Guarda la clave del operador que elegiste y el checkpoint de forma independiente al reporte. Para verificar después, incluso en otro PC, sustituye los marcadores por los valores impresos originalmente:

```powershell
.\.venv\Scripts\python.exe scripts/gateway_v2.py verify results/gateway-coop-01/report.json --trusted-operator HEX_CLAVE_PUBLICA --known-head HEX_CHECKPOINT
```

No uses como fuente de confianza la clave o el checkpoint de un archivo recibido de un desconocido. Una verificación archivada sigue funcionando después de la expiración, pero no se pueden añadir estados nuevos fuera del plazo.

## 2. Qué demuestra

| Operador ficticio | Tarifa experimental | Comisión sobre 50.000.000 sats |
|---|---:|---:|
| A | 2 bps (0,02%) | 10.000 sats |
| B | 1 bp (0,01%) | 5.000 sats |

La fórmula es `ceil(precio_sats × bps / 10.000)`, sin float ni conversión. Para importes diminutos el redondeo al sat superior altera la tasa efectiva. Son tarifas de ejemplo, no óptimas ni cobradas. Las comisiones de red y remuneración del jurado corresponden a módulos separados.

El flujo:

1. Se generan cuatro claves distintas, dos para la operación comercial, dos para los operadores. En la demo cada operación tiene claves de comprador y vendedor nuevas; en producción la reputación comercial podría conservar una clave pública persistente del vendedor, sin reutilizar la del comprador.
2. A y B firman perfiles sintéticos con alias, alias hipotético de bot, ventana de validez y tarifa. Ambos declaran el mismo pool experimental de árbitros. La demo **no crea ni reserva árbitros**.
3. Los operadores cotizan el mismo acuerdo, ligado a compromiso de entregable, importe, categoría, nonce y plazo. El comprador elige (por defecto, menor tarifa) y las dos partes firman la cotización seleccionada.
4. El historial firmado encadena el estado anterior y la posición: AGREED → RECEIVED → ACCEPTED; o RECEIVED → REFUSED → DISPUTED. También se admite DISPUTED directamente desde AGREED o RECEIVED. El vendedor puede abrir disputa; no puede confirmar recepción/aceptación por el comprador.
5. Se serializa el paquete completo y el segundo operador puede verificarlo sin que el primero esté conectado. Firma una atestación del hash del paquete y checkpoint. No cambia la cotización pactada, no reasigna un escrow y no decide una disputa.
6. La revisión reconstruye el estado desde firmas y hashes, rechaza manipulaciones y compara el checkpoint previamente guardado. No depende del resumen de presentación.

| Caso | Estado esperado | Liquidación |
|---|---|---|
| `unconfirmed` | AGREED | NOT_RUN |
| `received` | RECEIVED | NOT_RUN |
| `cooperative` | ACCEPTED | NOT_RUN |
| `dispute` | DISPUTED | NOT_RUN |

Categorías: cambio BTC, bien físico, bien digital y servicio. Las categorías son datos del contrato; **no** verifican pago bancario, entrega ni calidad.

## 3. Fronteras de confianza

- El experimento reutiliza la firma y digest NIP-01 de la demo de comercio. Un evento demuestra posesión de una clave al firmarlo, no identidad real, independencia de jurados, verdad de un documento ni honestidad.
- El alias `@synthetic_…bot` es un mero dato firmado por el operador. No acredita control sobre Telegram. Las claves de Nostr se usan en formato hexadecimal de eventos NIP-01; los clientes pueden mostrarlas como npub según NIP-19.
- La cotización exige la identidad del operador fijada por el cliente, validez temporal de perfil/cotización, términos exactos, precio y comisión correctos. Los tiempos de los eventos son declaraciones firmadas, no un sellado temporal independiente.
- La verificación de un informe exige la clave conocida del operador seleccionado. A y B son claves distintas controladas por **un mismo proceso de laboratorio**: no prueba independencia humana ni infalsificabilidad de la identidad del operador observador.
- El replay de pasos dentro de un contrato, el cambio de orden, las ramas incompatibles o el retroceso respecto a un checkpoint conocido son detectables. Sin checkpoint previo, una copia válida pero antigua podría pasar inadvertida; no hay consenso distribuido ni persistencia compartida del registro. Se necesita resolver concurrentes, anti-equivocación y disponibilidad antes de producción.
- Sólo se publican/exportan datos ficticios. El compromiso del entregable incorpora aleatoriedad nueva, no hay dirección física, teléfono, usuario real, token, seed, nsec ni clave privada.
- El informe privado de laboratorio sí contiene importe y claves públicas; **no sería un evento público adecuado para contratos reales**. No publicar perfiles del comprador, importes, expedientes, relaciones ni datos de entrega en relays.
- No hay código de transferencia en el gateway. Un estado ACCEPTED es una declaración firmada, no libera sats. No existe una llave de gasto del operador en esta demo. La prueba criptográfica de no custodia/restricciones la debe efectuar el módulo escrow de Regtest.

## 4. Adaptador Telegram/Nostr futuro (sin lock-in)

```text
Telegram opcional ───► aviso / localizador opaco (sin claves ni PII)
                              │
Cliente de usuario con firma local
                              ├─► Registro operadores (Nostr público: perfiles/tarifas)
                              ├─► Acuerdos / estado privado (cifrado, verificado por partes)
                              ├─► Escrow on-chain independiente del operador
                              └─► Liquidación Lightning de servicio/jurado
```

La web o cliente Nostr podrá hacer lo mismo. Nunca entregar el nsec al bot ni firmar contratos desde su backend. El bot debe limitarse a notificar y entregar referencias opacas de un solo uso; abrir exportaciones firmadas/cifradas desde el cliente, no desde el chat. Telegram puede correlacionar metadatos de quien usa su interfaz; no prometer anonimato frente a Telegram ni al proveedor. Si se requiere anonimato fuerte, ofrecer ruta no Telegram.

Para verificar control de dos identidades: el cliente genera un nonce aleatorio de caducidad breve; el operador firma desafío con su clave Nostr, y el bot responde al mismo desafío mediante el canal Telegram autenticado. El cliente compara el ID numérico estable del bot y la clave pública fijada; el alias @ es únicamente localizador mutable. Hace falta definir revocación/rotación y verificar canal auténtico. Esta prueba demostraría control simultáneo en ese momento, no reputación, no identidad humana, no custodia ni honestidad. No se implementa ni se ejecuta contra Telegram en esta versión.

El segundo operador debe poder leer, verificar y (en otra fase) transportar el expediente con consentimiento de las partes, pero no modificar tarifas acordadas ni elegir los resultados del contrato. Si el primer operador desaparece, las partes deben conservar su propio paquete, y el protocolo on-chain debe aplicar los mecanismos de recuperación acordados **sin depender de este gateway**.

Fuentes técnicas oficiales de referencia: [NIP-01](https://github.com/nostr-protocol/nips/blob/master/01.md), [NIP-19](https://github.com/nostr-protocol/nips/blob/master/19.md), [Telegram Bot API](https://core.telegram.org/bots/api), [RoboSats federation](https://github.com/RoboSats/robosats/blob/main/federation.md), [TapTrade](https://github.com/RoboSats/taptrade-core). Compatibilidad/independencia real, privacidad de tráfico, anti-Sybil y fallos de servicio permanecen como hipótesis por probar.

## 5. Tests y siguientes pasos

32 pruebas unitarias, incluyendo 16 combinaciones de las cuatro categorías y cuatro estados: tarifas, firmas, oferta caducada (también durante espera interactiva), doble acuerdo, firmas no autorizadas, trazabilidad anti-replay, rollback/fork, firma del observador, no PII, portabilidad, verificación histórica y CLI.

El integrador verificó las 32 con coincurve 21.0.0 real en Python 3.12 y filesystem escribible. El experimento común de `integration_v2.py` añade un compromiso bilateral que une el acuerdo de gateway al jurado y al escrow sintético. Sigue sin existir una integración real de Telegram o relay.

No activar APIs de Telegram, relays reales, red mainnet, pagos ni automatizaciones de GitHub. Este gateway necesita integración con escrow, incentivos y un protocolo real de distribución de mensajes. No es una plataforma de comercio en producción.
