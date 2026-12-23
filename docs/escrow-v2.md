# CypherLab v2 · Escrow experimental con Bitcoin Core

**Regtest exclusivamente, 0 sats reales.** No es un escrow en producción ni una auditoría de seguridad. No conectar a mainnet, testnet, signet, monederos reales ni servicios públicos. No reutilizar claves. El script demuestra primitivas, no justicia.

## Ejecutar en Windows

Desde el checkout local de la rama de investigación:

~~~powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install --only-binary=:all: -r requirements-commerce.txt
.\.venv\Scripts\python.exe -m unittest discover -s tests -v
.\.venv\Scripts\python.exe scripts/escrow_v2.py --mode offline --scenario partial --out escrow-offline-01
.\.venv\Scripts\python.exe scripts/escrow_v2.py --verify-file results/escrow-offline-01/report.json
~~~

El modo offline crea las claves efímeras y firmas reales ECDSA (coincurve/libsecp256k1). No llama a Docker, no ejecuta Bitcoin Script ni crea UTXO. El backend opcional cryptography de OpenSSL permite pruebas offline independientes si ya está instalado; la instalación recomendada es la dependencia coincurve fijada del proyecto.

Con el laboratorio local habitual en Docker Desktop/WSL2, sin puertos expuestos:

~~~powershell
.\.venv\Scripts\python.exe scripts/lab.py up
.\.venv\Scripts\python.exe scripts/lab.py setup
.\.venv\Scripts\python.exe scripts/escrow_v2.py --mode regtest --yes-regtest --scenario cooperative --out escrow-coop-01
.\.venv\Scripts\python.exe scripts/escrow_v2.py --mode regtest --yes-regtest --scenario partial --out escrow-partial-01
.\.venv\Scripts\python.exe scripts/escrow_v2.py --mode regtest --yes-regtest --scenario no-quorum --out escrow-recovery-01
~~~

Cada comando necesita un nombre de salida nuevo. El ledger no se borra entre experimentos. Cada ejecución crea una financiación distinta, conserva su evidencia y mina bloques de Regtest. Puede ejecutar cada escenario independientemente. No volver a llamar automáticamente si una transmisión resulta incierta.

### Parámetros y escenarios

| Parámetro | Por defecto | Límites del laboratorio |
|---|---:|---|
| --amount-sat | 100.000 | 10.000–1.000.000.000 sats ficticios |
| --fee-sat | 2.000 | 1.000–100.000, máximo 20% del principal |
| --jury | 7 | 7 con 5 firmas; 10 con 7 firmas |
| --delay-blocks | 6 | 2–144 bloques Regtest |
| --mode | offline | offline o regtest (requiere --yes-regtest) |
| --out | escrow-v2-01 | nombre nuevo bajo results/ |

La financiación contiene principal + comisión de liquidación fija. La comisión de financiación se añade aparte y la devuelve Bitcoin Core. La cuantía elegida es una muestra, **no** recomendación de tarifa. La comisión de liquidación es fija porque ambas partes autorizan exactamente los outputs antes de financiar; un mercado real requeriría estrategia de CPFP o alternativas previamente firmadas para variación de tarifa, sin romper las autorizaciones.

| --scenario | Acción de liquidación |
|---|---|
| cooperative | Ambas partes firman tras conformidad ficticia; paga 100% al vendedor |
| seller-win | 5/7 o 7/10, paga vendedor 100% |
| buyer-win | 5/7 o 7/10, devuelve comprador 100% |
| partial | 5/7 o 7/10, vendedor 70% (redondeo entero inferior), comprador resto |
| no-quorum | Rechazo de quórum insuficiente, espera hasta CSV, recuperación pactada |
| receipt-only | Recepción ficticia, no conformidad ni firma cooperativa completa; recuperación pactada tras CSV |
| timeout | Recuperación pactada tras CSV |

Para la recuperación *de esta demo* las partes aceptan por adelantado 50/50. **No** es veredicto, sanción ni solución de validez universal. Una recuperación injusta en un caso real es motivo para no usar esos términos. Un timeout de bloques no constituye vencimiento de las vías cooperativa o de disputa; ambas pueden seguir siendo válidas y competir con la recuperación por el mismo UTXO. No hay apelación ejecutada en cadena en esta versión.

## Qué añade frente al 2/2 anterior

Las tres rutas comparten un P2WSH de SegWit v0. Hay seis claves independientes para comprador/vendedor (dos por finalidad) y 7 o 10 claves de árbitro fijadas antes de financiar.

~~~text
PUSH32(commitment) DROP
IF
    2 <coop B> <coop S> 2 CHECKMULTISIG
ELSE
    IF
        2 <template B> <template S> 2 CHECKMULTISIGVERIFY
        M <jury pubkeys...> N CHECKMULTISIG
    ELSE
        <delay> CHECKSEQUENCEVERIFY DROP
        2 <recovery B> <recovery S> 2 CHECKMULTISIG
    ENDIF
ENDIF
~~~

1. Construir términos y script, derivar dirección P2WSH bcrt1.
2. Firmar transacción de financiación local (solo entradas nativas witness, sin scriptSig maleable), **sin enviarla aún**. Determinar txid y output.
3. Ambas partes generan y verifican autorizaciones ECDSA SIGHASH_ALL de los resultados 100/0, 0/100, 70/30 y recuperación. Guardar la recuperación firmada y verificar su decodificación con Core **antes de financiar**.
4. Financiar, minar una confirmación y comprobar el UTXO. Solo entonces representar la conformidad/recepción/disputa ficticia.
5. Demostrar con testmempoolaccept (sin difundir alternativas): una sola firma cooperativa rechazada; reutilización de las dos firmas de plantilla en la rama cooperativa rechazada; jurado con quórum que intenta desviar a otra dirección rechazado; jurado insuficiente rechazado; recuperación temprana rechazada; cada una de las tres transacciones preautorizadas con quórum válido aceptada.
6. Difundir **un único resultado**. Si es recuperación, esperar y comprobar la madurez. Minar y verificar txid, outpoint original, witness script, outputs, importes, tarifa, confirmaciones y UTXO gastado.

Las firmas de ambas partes comprometen todos los outputs y el prevout usando [BIP143](https://github.com/bitcoin/bips/blob/master/bip-0143.mediawiki). Los árbitros solos no pueden fabricar otras distribuciones. Un jurado corrupto que alcance el umbral **sí** puede escoger alguno de los resultados preautorizados aunque sea injusto. Las claves de plantilla y de recuperación no pueden coincidir con las cooperativas: SIGHASH_ALL no autentica el selector de rama witness y reutilizar las mismas claves permitiría saltarse la condición de árbitros. Dos partes que cooperan voluntariamente conservan poder de disponer de sus fondos. El script no demuestra hechos del mundo físico. 

La recuperación usa [BIP68](https://github.com/bitcoin/bips/blob/master/bip-0068.mediawiki) y [BIP112](https://github.com/bitcoin/bips/blob/master/bip-0112.mediawiki). La prueba de una firma insuficiente y el reloj CSV dependen del nodo real, no de un intérprete Python inventado.

## Opcional: vincular Nostr y claves on-chain

Una vez integrados scripts/jury_v2.py y escrow_v2.py en la misma rama:

~~~powershell
.\.venv\Scripts\python.exe scripts/escrow_v2.py --mode offline --link-jury --scenario partial --out escrow-linked-7-01
.\.venv\Scripts\python.exe scripts/escrow_v2.py --mode offline --link-jury --jury 10 --amount-sat 100000000 --scenario seller-win --out escrow-linked-10-01
.\.venv\Scripts\python.exe scripts/escrow_v2.py --mode regtest --yes-regtest --link-jury --scenario partial --out escrow-linked-chain-01
~~~

Este flag pide la misma política provisional de selección (menos de 100.000.000 sats → 5/7, si no → 7/10). El umbral es experimental, no óptimo demostrado. Cada clave Nostr BIP340 seleccionada firma un evento de vinculación a una clave ECDSA comprimida distinta; esa segunda clave demuestra a su vez posesión mediante firma ECDSA del id del evento. El hash del conjunto de política, panel, términos previos y vínculos pasa al manifiesto que compromete el script P2WSH. El verificador reconstruye el compromiso y comprueba ambos tipos de firmas y orden exacto. Los votos de prueba se verifican y la ruta escogida de disputa utiliza los índices de los votantes seleccionados que firmaron ese resultado ficticio. No aparecen secretos en el JSON.

**Límite importante:** jury_v2.demo crea el ejercicio de selección y votos firmados sintéticos en una sola invocación, antes de financiar. Por eso esta integración demuestra pertenencia de las claves y coherencia de transacciones/umbral, no una ceremonia real cronológicamente válida. Hace falta separar selección previa, envío/recepción de bienes, dossier cifrado y votación posterior antes de uso real. Las comprobaciones de alternativas autorizadas son pruebas hipotéticas, no varios veredictos de un mismo conjunto de personas.

## Evidencias y relectura

El archivo results/<out>/report.json contiene manifiesto público ficticio, hash, script, claves públicas, pares de firmas de plantilla, recuperación firmado, txids candidatos, estado y checks. En modo linked incluye transcript de jurado y vínculos. Nunca exporta claves privadas.

- OFFLINE_SIGNATURES_ONLY: firmas, serialización y compromisos. No implica consenso, UTXO ni pago.
- PRE_FUNDING_READY: política/recuperación preparadas, antes de transmitir.
- FUNDING_ATTEMPT / FUNDED_CONFIRMED / PAYOUT_ATTEMPT: etapas intermedias; no duplicar.
- CONFIRMED: pretende emitirse **solo** al verificarse liquidación contra el nodo Bitcoin real. No prueba pago Lightning.
- FAILED_OR_UNCERTAIN_DO_NOT_RETRY: inspeccionar txids originales, no iniciar otro pago.

El verificador --verify-file solo reevalúa compromisos y firmas de un reporte; no confirma que la financiación o pago estén en la cadena. Para revalidar el UTXO y la transacción, consultar Core del mismo laboratorio local mediante lab.btc/getrawtransaction y gettxout. Si la financiación quedó pendiente/confirmada sin liquidar, el raw de recuperación está en el JSON, disponible para la vía pactada tras el delay. No difundirlo hasta verificar prevout, script, outputs y madurez. No borrar el ledger ni recomenzar el experimento a ciegas si sucede una interrupción.

## Estado de verificación

- 19 pruebas unitarias integradas PASS con coincurve 21.0.0, incluyendo 5/7 y 7/10, verificación de vínculos Nostr/ECDSA, integridad de los reportes, mutación de outputs/fees/outpoints, key purpose, test de umbrales de witness y falta de autorización para modo Regtest.
- Las 15 pruebas iniciales de la capa ECDSA también pasaron con cryptography 50.0.0 (backend alternativo); las de vinculación necesitan coincurve.
- **Bitcoin Core / Docker / LND E2E: NOT TESTED en el entorno de creación.** No había binarios ni daemon Docker disponibles. Ejecutar los comandos anteriores en el ordenador del usuario para obtener confirmaciones reales de Regtest, o conservar exactamente el rechazo si no funciona.
- Todos los actores y wallets son ficticios, las claves se controlan en un proceso local; no es prueba de independencia de siete/diez humanos ni de seguridad contra Sybil/colusión. No hay fianzas confiscables, pago LN, prueba legal de entrega, transportista real, apelaciones, red Nostr real, interfaz de cliente autónoma, recuperación por PSBT distribuidas ni seguridad de producción. La verificación de saldos y tarifas LN corresponde a otro experimento.


## Auditoría posterior del integrador

La verificación offline comprueba también el testigo del payout elegido (estructura, CompactSize, firmas por rama y firmas ECDSA de los jurados Nostr vinculados). Si cambia solo el witness el txid puede permanecer igual; la prueba negativa detecta ese caso. Los informes offline contienen `payout_candidate_txid` y `payout_raw_tx` que no son transacciones difundidas ni confirmadas. La entrega de prueba integrada en `integration_v2.py` comparte un contrato firmado por ambos actores con el expediente de gateway, el jurado, las pruebas digitales y el plan de honorarios. En el fixture todos los votos/actores se generan en un proceso local; no es una ceremonia descentralizada real.

El equipo verificó 22 pruebas del módulo escrow (incluyendo casos 5/7 y 7/10, con y sin vínculo de jurado y testigos alterados). Se contrastaron además candidatos con el ejecutable oficial bitcoin-tx 32.1, sin RPC. La aceptación de consenso/mempool y los balances on-chain requieren aún la ejecución con Bitcoin Core real en Docker local.
