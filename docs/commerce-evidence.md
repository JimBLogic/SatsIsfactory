# CypherLab Lite — contrato, recepción, pruebas y arbitraje

**Misión de investigación local, no producto financiero.** Esta etapa separa evidencias, aceptación, liquidación Bitcoin y routing Lightning. Solo fondos ficticios Regtest y claves Nostr recién generadas, nunca cuentas reales. No se conectan relays ni servicios CAPTCHA. No hay GitHub Actions, ni coste, ni publicación de datos.

## 1. Prueba que se puede ejecutar sin Docker

En tu PC personal, usa Python 3.12 o 3.13 (las ruedas de Coincurve 21.0.0 no cubren todos los Python nuevos). PowerShell, en la rama cypherlab:

~~~powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install --only-binary=:all: -r requirements-commerce.txt
.\.venv\Scripts\python.exe -m unittest discover -s tests -v
.\.venv\Scripts\python.exe scripts/commerce.py --scenario received-only --out receipt-01
.\.venv\Scripts\python.exe scripts/commerce.py --scenario accepted --out accepted-01
.\.venv\Scripts\python.exe scripts/commerce.py --scenario refused --out refused-01
.\.venv\Scripts\python.exe scripts/commerce.py --scenario unconfirmed --carrier-claim --out unconfirmed-01
~~~

El precio de prueba es por defecto 50.000.000 sats **modelados**, no se envían. Para probar el jurado mayor:

~~~powershell
.\.venv\Scripts\python.exe scripts/commerce.py --amount-sat 100000000 --scenario accepted --out jury-10-01
~~~

Cada comando genera un directorio irrepetible bajo results/ (ignorado por Git):
- report.json con las claves **públicas** generadas, contrato firmado por ambos, anuncios de disponibilidad y check-in firmados, ranking, suplentes, evidencias y resultado.
- challenge-1.svg es el QR de recepción. challenge-2.svg aparece si además se simula aceptación o rechazo. Ábrelos en tu navegador sin enviar los datos a servicios.
- Los QR contienen un reto del vendedor firmado, no claves privadas, dirección física ni contenido de bienes. Leer un QR no crea una firma ni autoriza dinero.

Control humano: añade --gate manual. Se solicita un código aleatorio local **antes de firmar o financiar**. Cancelar, fallar o cerrar entrada detiene el comando. --gate auto-test solo automatiza una prueba sintética sin red; no resuelve CAPTCHAs de terceros ni demuestra identidad humana. La puerta manual tampoco es protección antibot de producción. Un sistema real necesitaría una solución de accesibilidad y anti-Sybil que no dependa de un custodio de identidades. Nunca habilitar auto-test en producción.

## 2. Qué vale como prueba

| Evento | Qué acredita en el laboratorio | Qué NO acredita |
|---|---|---|
| AGREED comprador + vendedor | Dos claves concretas firman exactamente el mismo hash de condiciones | Que sean personas distintas o tengan identidad legal |
| Reto firmado por vendedor, QR | Vincula pedido, hash del contrato, paquete, entregable, comprador, nonce de un solo uso, acción y expiración | Que un repartidor entregó un paquete |
| RECEIVED firmado por comprador | Esa clave afirma haber recibido ese paquete | Contenido correcto, estado, calidad, aceptación ni pago |
| ACCEPTED firmado por comprador | Aceptación separada, nuevo nonce, referencia a recibo, autorización **de política** para cooperar | No es una firma Bitcoin ni liquida automáticamente |
| REFUSED firmado por comprador | Rechazo explícito conservado como evidencia | Que exista fraude; se requiere investigar |
| Sin firma de recepción | El estado queda AGREED con UNCONFIRMED_NOT_NONDELIVERY | La ausencia no demuestra que no se entregó |
| CARRIER_CLAIM opcional | El vendedor firma el hash de un documento alegado, con fuente declarada | Firma del transportista; autenticación del emisor aún no realizada |
| EVIDENCE_MANIFEST | Un participante firma los hashes etiquetados de sus evidencias privadas y el hash de contrato/entregable | Veracidad del contenido, origen físico o ausencia de edición previa |

No aceptar capturas de pantalla como único criterio; una firma y un hash impiden cambiar bytes sin detección **después** de firmar, no acreditan que lo firmado sea cierto. La recepción certificada es una señal adicional.

### Bienes físicos de valor: política propuesta antes de financiar

1. Ambas partes fijan fabricante/modelo, identificador/serial (su hash o referencia privada), condiciones de inspección y plazos, importe, gasto máximo, reparto y salida ante falta de quórum. Si no pueden acordar una evidencia verificable, se limita la exposición por hitos o se rechaza la operación.
2. Cualquier transportista: justificante verificable de envío/recepción, referencia de seguimiento, sello/identificación del paquete y firma/confirmación de quien recibe. Comprobar procedencia con fuente del transportista; sin API, no fingir autenticidad. No ligar el protocolo a un operador nacional.
3. Vendedor: fotos de contenido, serial y embalaje/sello antes de cerrar. Comprador: fotos de estado al recibir y video desde paquete sellado hasta el contenido/serial, sin cortes en el tramo relevante. Puede existir una entrega a un tercero o recepción sin inspección.
4. Cada parte conserva su material original y firma un manifiesto con hashes de archivos, contrato/pedido, tipo, fecha declarada y fuente. Las evidencias de terceros deben guardar la firma/procedencia original si existe. En el prototipo son hashes de etiquetas inventadas, no archivos reales.
5. Cifrar los activos de forma privada directamente para las partes y los árbitros autorizados; no publicar nombres, domicilios, seriales sin protección, fotos, videos, identificadores de seguimiento o claves en relays públicos. La transferencia cifrada real está **pendiente**. El demo no almacena ni transmite medios.
6. Firmar RECEIVED primero; tras inspección, firmar ACCEPTED, REFUSED o plantear disputa. La firma de recepción no equivale a renunciar a una reclamación posterior. Ni pruebas visuales ni firma de transportista garantizan justicia perfecta. Para operaciones de alto riesgo, acordar peritaje, perito y coste.

La demo verifica formato y firma BIP340 de eventos tipo NIP-01 utilizando libsecp256k1, el contexto del contrato, nonce, acción, expiración y antirreplay en una sesión local. El identificador de evento y el hash del contenido se recalculan. El tipo 20088 y las etiquetas son **solo experimentales locales**, no un NIP registrado. No hay persistencia distribuida de nonces aún, de forma que no se debe usar esta demo como backend multiusuario.

### Privacidad asimétrica (diseño, no implementado aún)

- Vendedor: npub comercial persistente para construir reputación verificable; no obliga a exponer su identidad legal públicamente. Comprador: clave Nostr nueva por contrato, sin enlace público obligatorio a otras compras.
- Para bienes físicos, entrega de los datos imprescindibles únicamente al vendedor/transportista autorizado. No prometer anonimato frente a quien efectivamente entrega el paquete. Para servicios digitales, no solicitar datos innecesarios.
- Evidencia para el jurado: versión redactada por defecto, acceso cifrado y limitado a datos originales solo cuando sean necesarios para resolver el caso. Ninguna dirección, nombre, seguimiento, foto o vídeo en eventos públicos; evitar reutilización de claves de pago y metadatos de red que permitan correlacionar operaciones.
- Compromisos sobre datos de baja entropía (por ejemplo, direcciones o números de seguimiento): no publicar su hash directo; si es imprescindible comprometerlos, usar aleatoriedad secreta independiente, mantenerla privada y revelar únicamente ante necesidad. Documentar retención, borrado y quién accede a cada evidencia. En esta demo se generan identidades ficticias por ejecución, sin transferencia de medios ni persistencia del vendedor: estos controles son requisitos futuros, no garantías demostradas.

## 3. Jurados, suplentes y fianzas

- 24 candidatos son entidades ficticias, cada cual con una clave recién creada. No certifica 24 humanos ni resistencia a Sybil.
- Declaraciones firmadas de disponibilidad, se congela la lista, se toma semilla aleatoria local y se ordenan claves por hash reproducible. Se verifican check-ins firmados solo dentro del conjunto invitado y se eligen titulares por orden de ranking.
- 5/7 con cinco suplentes; 7/10 con seis suplentes a partir del **umbral experimental de 100.000.000 sats**, no norma final. Dos ausencias sintéticas activan suplentes antes de fijar y firmar el jurado; si falta un jurado completo, se aborta. No hay sustitución posterior a financiación implementada.
- La selección usa una semilla generada en un único proceso, **no un sorteo descentralizado**. Pueden comprobarse resultados pero no independencia del coordinador. Siguiente paso: acuerdo de roster por ambos, fuente de azar verificable e imprevisible elegida antes de conocer su salida.
- Fianza 20.000 sats y remuneración por árbitro 5.000 sats son cifras modeladas que pueden rechazar los participantes. No hay pago o confiscación implementados, no hay bote. Separar ausencia previa de incumplimiento tras aceptar, no penalizar minoría honesta.
- El resultado posible 100% a vendedor, 100% a comprador y 70/30 se compromete en los términos, pero no se aplica a una transacción arbitrada todavía. Si no hay quórum nunca se presume culpabilidad. La garantía de salida, pagos Lightning por trabajo, defensa ante colusión y contrato con firmas por umbral quedan pendientes.

## 4. Prueba Bitcoin y Lightning real (Regtest, nunca mainnet)

Lee primero [arranque existente](run-local.md). Solo con Docker Desktop en tu PC personal:

~~~powershell
.\.venv\Scripts\python.exe scripts/lab.py up
.\.venv\Scripts\python.exe scripts/lab.py setup
.\.venv\Scripts\python.exe scripts/lab.py status
.\.venv\Scripts\python.exe scripts/commerce_regtest.py --scenario received-only --gate auto-test --out chain-no-fund-01
.\.venv\Scripts\python.exe scripts/commerce_regtest.py --scenario accepted --gate manual --out chain-coop-01
.\.venv\Scripts\python.exe scripts/lab.py pay
.\.venv\Scripts\python.exe scripts/lab.py stop
~~~

El primer comando commerce_regtest para RECEIVED solo escribe un informe, no llama a Docker/RPC. El segundo **si aceptas el reto manual** prueba la primitiva cooperativa: se genera evidencia ficticia aceptada, se verifica que toda la red local es Regtest y que Compose sigue siendo la red interna existente, se crean dos claves Bitcoin nuevas independientes de las Nostr y se financia un P2WSH 2-of-2 con 11.000 sats falsos. Una firma debe ser rechazada por Core; dos permiten enviar 10.000 sats al nodo Seller (1.000 sats fee explícito de prueba, sin contar la financiación). Se guardan TXID de financiación y salida, confirmaciones, tamaño, rechazo de una firma y resultado de la comprobación de dos. No se guarda ninguna clave nueva. Si falla tras financiación, los sats falsos pueden quedar irrecuperables por ser claves efímeras; se guarda evidencia y no se reintenta automáticamente.

**Es una demostración separada de firmas y liquidación cooperativa**, no escrow financiado antes de la entrega ni un contrato donde el recibo Nostr sea ejecutado por Bitcoin Script. El jurado aún no puede liquidar. El comando existente lab.py pay demuestra, de forma independiente, una factura real BOLT11 local Buyer→Router→Seller de 10.000 sats ficticios; no es pago a árbitros. Para comparar, mide los costes de esta ruta y de una futura ruta con pagos individuales, no los mezcles con el precio de la demo. El ledger no se borra.

## 5. Verificación y límites (23/12/2026)

- **PASS:** 26 pruebas específicas con Python 3.12 y Coincurve 21.0.0 real; firmas NIP-01 BIP340, contrato, suplentes, check-in, manifiestos, replay, expiración, manipulación, clave incorrecta, pedido/acción incorrectos, falta de jurado y puerta manual. Las pruebas sin Coincurve instalado se marcan SKIP y no rompen el laboratorio base.
- **PASS:** las cuatro rutas CLI de evidencia, QR SVG generados y XML legible; negativa ante RECEIVED antes de RPC. No se probó lectura con cámara de móvil.
- **NOT TESTED:** entorno Docker, financiación/mempool/confirmación on-chain, Lightning, garantías de pago, elección descentralizada, custodia, resistencia real a Sybil, validez de documentos/logística. El ordenador utilizado para pruebas no tenía Docker. No declarar el flujo completo operativo.
- No se ejecutó código de terceros de proyectos comparados. Solo dependencias fijadas de Python y las referencias públicas de protocolo.

Fuentes técnicas: [NIP-01](https://github.com/nostr-protocol/nips/blob/master/01.md), [Coincurve API](https://ofek.dev/coincurve/api/), [qrcode 8.2](https://pypi.org/project/qrcode/8.2/), [createmultisig Core 32](https://bitcoincore.org/en/doc/32.0.0/rpc/util/createmultisig/), [signrawtransactionwithkey Core 32](https://bitcoincore.org/en/doc/32.0.0/rpc/rawtransactions/signrawtransactionwithkey/), [contratos multi-oráculo DLC](https://github.com/discreetlogcontracts/dlcspecs/blob/master/MultiOracle.md), [azar verificable drand](https://docs.drand.love/).
