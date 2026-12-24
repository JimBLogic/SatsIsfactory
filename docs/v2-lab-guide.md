# SatsIsfactory · guía de laboratorio

## Qué cambia y qué NO cambia

Un único laboratorio privado y reproducible para comprobar si tiene sentido una capa de protección comercial **denominada en satoshis**, no otro exchange. Se preserva todo el histórico de la rama. No se crean cuentas reales, operadores externos, bots públicos, relays ni tokens; no se ejecutan GitHub Actions, ni hay monedas de valor real.

La experiencia más completa **offline** comparte un único contrato: dos operadores de prueba cotizan, comprador/vendedor firman el acuerdo con claves Nostr frescas, se congela el jurado, se vincula cada jurado Nostr a su propia clave ECDSA de liquidación, y ambos contratantes firman el compromiso del escrow y un outpoint exclusivamente ficticio. Se comprueba el recibo/aceptación, un dossier digital sintético, una resolución y el testigo de la transacción correspondiente. La planificación de remuneraciones usa ese mismo comité. El operador alternativo puede verificar el expediente sin cambiar el contrato ni firmar fondos.

Regtest real es otra etapa: Bitcoin Core y LND genuinos en Docker aislado, con selección de jurado y plantillas preautorizadas, pero todavía no un servicio real que reciba votos después de financiar. Su ejecución local debe confirmarse antes de atribuirle éxito. En la prueba Lightning todos los receptores simulados usan facturas distintas de un único LND de laboratorio, no siete nodos humanos independientes.

## 1. Ejecuta desde tu PC Windows

Descarga el ZIP del repositorio público, descomprímelo y abre PowerShell o CMD en la carpeta que contiene `Run-CypherLab.cmd`. No necesitas inicializar submódulos: el material externo es referencia mediante enlaces.

Instala Python 3.12 si no lo tienes (https://www.python.org/downloads/windows/). No hace falta GitHub Actions ni una cuenta/API/clave Nostr, ni Docker para el primer paso. No inicialices submódulos: sirven de referencias y no son dependencias.

En la raíz:

```powershell
.\Run-CypherLab.cmd --include-synthetic-fixtures
```

El lanzador crea una venv local si falta e instala versiones fijadas de coincurve y qrcode si no están disponibles. Si prefieres instalar manualmente:

```powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install --only-binary=:all: -r requirements-commerce.txt
.\.venv\Scripts\python.exe scripts/run_suite_v2.py --include-synthetic-fixtures
```

Comprueba que no hay FAIL. Los tests reales de red dirán NOT TESTED en el modo offline. Las pruebas de dinero real no existen.

## 2. Prueba Bitcoin y Lightning Regtest

En tu **PC personal** abre [Docker Desktop](https://docs.docker.com/desktop/setup/install/windows-install/) con WSL2. Verifica `docker version`. No utilices un daemon remoto ni variables `DOCKER_HOST`/`DOCKER_CONTEXT`. La composición crea un Bitcoin Core y cuatro LND, red interna sin puertos expuestos; los fondos solo existen en Regtest. El primer arranque puede descargar imágenes. No use Docker Desktop si tus condiciones de licencia requieren un plan de pago.

Solo pago de referencia, dos saltos:

```powershell
.\Run-CypherLab.cmd --include-synthetic-fixtures --regtest
```

Después, en una nueva ejecución, matriz de nueve casos de escrow reales (incluye 5/7 y 7/10, todos con vinculación Nostr/ECDSA):

```powershell
.\Run-CypherLab.cmd --include-synthetic-fixtures --regtest --escrow-regtest
```

Para intentar además la remuneración de siete jurados ficticios, **solo tras superar todas las pruebas de escrow**:

```powershell
.\Run-CypherLab.cmd --include-synthetic-fixtures --regtest --escrow-regtest --rewards-regtest
```

No es necesario ejecutar las tres secuencias: si tienes Docker listo, empieza por la última directamente. Las primeras etapas se ejecutan en orden y si fallan no se inicia la siguiente. Se mina y se usa liquidez ficticia. Cada ejecución crea candidatos nuevos y conserva las bases Docker y las transacciones anteriores. No se borra nada ni se reintenta automáticamente una operación ambigua. El test de remuneración usa siete facturas de 10.000 sats a un nodo receptor común, diferencia siete identificadores, comprobación del emisor y receptor, ruta de dos saltos y presupuesto máximo. La remuneración real queda condicionada al reporte de un payout confirmado y a verificar el gasto del outpoint + plantilla + testigo con Core.

El entorno Docker de Logic no estaba disponible; las pruebas nativas del daemon quedaron bloqueadas por permisos de RPC local del entorno. El script está preparado, no se afirma que haya confirmado las operaciones. Si falla en tu PC, envía el **log de esa ejecución** antes de repetir. Si quieres detener la red conservando todos los volúmenes:

```powershell
.\.venv\Scripts\python.exe scripts/lab.py stop
```

### Verificador Bitcoin Core offline opcional

Si ya tienes el ejecutable oficial local de Bitcoin Core 32.1 (verifica la firma/checksum oficial, no descargues binarios desconocidos), puedes comprobar el formato de todas las transacciones candidatas sin daemon ni RPC:

```powershell
.\Run-CypherLab.cmd --core-tx "C:\Program Files\Bitcoin\daemon\bitcoin-tx.exe" --include-synthetic-fixtures
```

Ajusta la ruta a tu instalación, es un ejemplo. Logic usó la distribución Linux oficial, SHA256 verificado y dos firmas válidas de builders (Ava Chow y Michael Ford). La decodificación no verifica consenso, maturación CSV ni existencia del UTXO.

## 3. Qué debes pasarme para analizar resultados

`results/suite/<fecha>-<id>/`:

- `summary.json`: resumen procesable, versiones, hashes SHA256 de cada módulo y estado git cuando existe.
- `report.md`: tabla legible; PASS/FAIL/SKIP/NOT TESTED, esperado/observado, segundos.
- `tests/*.json`: una ficha por prueba y experimento (incluye parámetros, resultados y enlace al reporte original cuando procede).
- `economics-matrix.json`: 216 escenarios matemáticos exactos, no son observaciones estadísticas.
- Los expedientes firmados están bajo `results/integrated-<id>-.../report.json`, `escrow-fixture.json`, `linked-<id>-.../report.json`, `reward-plan-<id>-.../report.json` y los candidatos Regtest bajo `results/suite-escrow-.../report.json`. Si una recompensa queda incierta, preserva `results/rewards-ledger/<txid>/report.json` y la base SQLite del mismo usuario `~/.satsisfactory/regtest-rewards-v2.sqlite3`; no borres ni reintentes el diario. [Guardia de repetición y límites](reward-replay-guard.md).

Puedes adjuntar el JSON consolidado y Markdown primero. Si hace falta te pediré solo los originales concretos. Los reportes contienen datos de prueba (incluidos canarios claramente ficticios con la bandera), nunca copies claves privadas, seeds ni datos de personas reales a este repositorio. Los directorios de resultados están ignorados por Git. En Windows puedes seleccionar los archivos a mano o comprimir **solamente los informes solicitados**, no la venv ni volúmenes Docker.

## 4. Casos cubiertos y reglas de aceptación

| Escenario | Esperado | Riesgo que se prueba |
|---|---|---|
| Cooperativo | Aceptación, 2/2; cero remuneración de jurado | No forzar arbitraje |
| Recepción sin conformidad | Recibo firmado, no autorización automática de cobro | Entrega no equivale a contenido/calidad |
| Vendedor | 100 % vendedor con 5/7 o 7/10 | Solo salida preautorizada |
| Comprador | 100 % comprador con cuórum | Falso entregable/condiciones pactadas |
| Parcial | 70 % vendedor, 30 % comprador | Reparto acordado, suma exacta |
| No-cuórum | Sin veredicto; recuperación preacordada | Bloqueos, ausencias, disenso |
| Timeout (específico escrow) | Recuperación CSV solo tras madurez | Pago prematuro rechazado |
| Ataques de prueba | Firma modificada, quorum insuficiente, cambio de outputs, testigo incorrecto y replay rechazados | No confiar en txid o estado HTTP |
| Competencia | 2 bp vs 1 bp, segunda clave verifica el mismo expediente | No otorgar custodia al operador |
| Privacidad | Canarios sintéticos en vista local, no en dossier/export público | Riesgo de correlar compradores |

El 50/50 de la recuperación es una condición preacordada **solo de la demo**, no una regla justa universal: podría ser inaceptable para quien ya entregó un bien caro. Las vías de disputa y cooperación pueden competir con la recuperación por el mismo UTXO; CSV permite el nuevo gasto después de su plazo, no desactiva los anteriores. Los tiempos y votantes simulados no prueban arbitraje independiente ni veracidad de una entrega.

## 5. Qué diferencia buscamos frente a alternativas

- [Gateway y competencia](gateway-v2.md): operador como servicio; interfaz Telegram opcional de avisos sin claves ni evidencias privadas. Sin API ni bot público todavía.
- [Jurado](jury-v2.md): roster firmado, 5/7 y 7/10, tres resultados y no-cuórum, evidencia de equivocation sin castigo automático a la minoría.
- [Escrow](escrow-v2.md): tres vías Bitcoin P2WSH, dos partes preautorizan todos los destinos; jurados no redirigen arbitrariamente.
- [Privacidad](privacy-v2.md): dossier minimizado, compromisos salados y alias por caso. No redacción de vídeo real ni anonimato absoluto.
- [Economía](economics-v2.md): costes, disponibilidad, colusión y rentabilidad bilateral.
- [Runner](run-suite-v2.md): detalles de logs.
- [Revisión independiente](v2-review.md): falsación, riesgos y siguientes pasos.

Un bot con un npub no convierte automáticamente en independientes a los árbitros. Los datos del envío real, el tráfico y BTC on-chain pueden revelar relaciones. La interfaz alternativa no es opcional desde el punto de vista de supervivencia: el contrato debe poder salir sin ningún operador como custodio.

## 6. Siguiente milestone después de tus resultados

1. Confirmar con Core los casos y balances reales de Regtest, incluidos outputs y fallos negativos; revisar cualquier NOT TESTED.
2. Partir la ceremonia en una fase prefinanciación auténtica y otra posentrega: el fixture actual genera toda la historia en un proceso. Asegurar intercambio y almacenamiento seguro de paquetes de recuperación por ambas partes.
3. Separar nodos/identidades de remuneración Lightning: el pago a siete facturas del mismo receptor demuestra liquidación del protocolo, no una pluralidad de personas. Probar liquidez, caídas, reorgs y factura duplicada.
4. Capturar evidencia digital con contrato y criterio de calidad verificable. Permanecer en el laboratorio hasta que ese flujo realmente reduzca riesgo/coste para las dos partes; físico/fiat externo requieren pruebas de autenticidad y divulgación mínima adicionales.

No pasar a mainnet, ni mover fondos reales, ni hacer despliegues externos.
