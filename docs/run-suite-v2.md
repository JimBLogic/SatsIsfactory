# CypherLab · ejecutar y recoger evidencia (Windows)

Este lanzador es una herramienta de investigación: ninguna operación usa mainnet ni dinero real. No abre Telegram, no publica en Nostr, no ejecuta GitHub Actions y nunca pide una semilla de cartera. Los módulos de privacidad, jurado, operador y matemáticas son experimentos, no un servicio de arbitraje certificado.

## Una sola orden: pruebas sin Docker

En PowerShell, dentro del repo (rama de CypherLab):

    py -3.12 -m venv .venv
    .\.venv\Scripts\python.exe -m pip install --only-binary=:all: -r requirements-commerce.txt
    .\.venv\Scripts\python.exe scripts/run_suite_v2.py

A partir de Python 3.12. La instalación de dependencias públicas requiere Internet; la ejecución offline no precisa red. No ejecutar código de submódulos externos automáticamente.

- Descubre los archivos locales tests/test_*.py y ejecuta cada módulo unittest en un proceso separado.
- Las pruebas deben ser offline por contrato del repositorio. Los futuros tests con RPC/Docker deben vivir bajo integration_*.py y añadirse explícitamente al modo Regtest, no al descubrimiento offline.
- Tiempo máximo por módulo: 180 s; personalizable con --test-timeout 600.
- Cada caso tiene PASS, FAIL, SKIP o NOT TESTED. Una prueba esperada como fallida se registra SKIP, jamás éxito.
- Registra una demostración adicional de privacidad con canarios artificiales y genera la matriz de 216 hipótesis económicas, comprobando que las probabilidades de cada fila suman exactamente uno. No certifica viabilidad económica.
- No se ejecutan contenedores ni una obligación de arbitraje real.

## Logs e informe

Cada ejecución crea una carpeta nueva e independiente results/suite/AAAAmmddTHHMMSSZ-id/:

| Archivo | Qué contiene |
|---|---|
| summary.json | Identificador, inicio/fin UTC, commit, cambios tracked, OS/Python, modo, totales y resultados completos. JSON pensado para análisis automático. |
| report.md | Resumen legible y enlace a cada evidencia. |
| tests/0001-pass.json, etc. | Un archivo por caso, con resultado esperado/observado, duración, estado, versión y localización del fallo cuando esté disponible. |
| Log de regtest.pay | Hash de pago, importe, fee, ruta de dos saltos y txids/confirmaciones de financiación. Solo campos expresamente admitidos del Regtest local. |
| Log de privacy.demo | Siete comprobaciones y resultado de cada canario según audiencia. |
| economics-matrix.json | 216 filas con supuestos y fracciones exactas. No son observaciones empíricas. |

Los stdout/stderr crudos, mensajes/valores de excepciones, parámetros de subtests, ubicaciones personales, seeds, macaroons, claves privadas y variables de entorno **no se guardan**. Esto evita que logs de errores incorporen datos innecesarios. Cuando una prueba falla, indica el tipo de error y fichero/línea dentro de scripts/ o tests/ si existe; se omite el texto arbitrario de la excepción. No es un sistema profesional de data-loss prevention. No introducir datos reales en el laboratorio.

Para ver literalmente los canarios ficticios de privacidad, solo en una prueba propia:

    .\.venv\Scripts\python.exe scripts/run_suite_v2.py --include-synthetic-fixtures

El informe incluye únicamente los valores ficticios conocidos de este experimento, nunca datos de otros archivos ni entradas arbitrarias. Mantener el informe local; lo puedes enviar a Logic cuando quieras revisar los resultados. Es posible generar un informe sin canarios literales (modo por defecto). Ambas rutas comparan los mismos ocho canarios artificiales; la opción no modifica las garantías del protocolo.

Envíame **summary.json** o **report.md**, y si una prueba falla su archivo JSON. No hace falta enviar Docker logs, bases de datos LND o configuraciones de wallet.

Códigos de salida: 0 sin fallos y sin pruebas solicitadas no ejecutadas; 1 fallo; 2 prueba solicitada no ejecutada. Una prueba SKIP no es un PASS. NOT TESTED en bloques Regtest y escrow no solicitados no hace fallar el modo offline.

## Opcional: prueba de Lightning real en Regtest local

Solo en tu PC personal, con Docker Desktop abierto y backend local:

    .\.venv\Scripts\python.exe scripts/run_suite_v2.py --regtest

Nunca uses un contexto Docker remoto. El script comprueba que Docker apunta a socket Unix o named pipe de Windows local, y que Compose cumple las restricciones de scripts/lab.py. Solo si pasan las pruebas offline y ese control se ejecuta lab.py up + setup + pay una vez. Puede requerir descargar las imágenes versionadas de Bitcoin Core y LND, no realiza compras. Verifica cadena Regtest, red interna y contenedores según el script original. El paso de pago debe acreditar importe 10.000 sats ficticios, ruta multisalto y confirmaciones de los outputs que financiaron ambos canales; un exit 0 sin evidencia no vale como PASS. No se repite automáticamente una operación ambigua.

La red se conserva entre ejecuciones. Una nueva ejecución explícita de --regtest puede generar un nuevo pago ficticio y gastar liquidez de salida. No reinicia el ledger ni genera automáticamente capacidad Lightning ilimitada. Si el canal se queda sin liquidez, registra el fallo y decide cómo recuperarlo. Para parar sin eliminar volúmenes:

    .\.venv\Scripts\python.exe scripts/lab.py stop

No uses docker compose down -v a menos que quieras destruir deliberadamente el laboratorio.

## Opcional: matriz de escrow on-chain

Añade la orden siguiente únicamente cuando quieras ejecutar las pruebas de escrow con BTC ficticio. Puede tardar más que el test de Lightning:

    .\.venv\Scripts\python.exe scripts/run_suite_v2.py --regtest --escrow-regtest

Después de que los controles previos y Lightning pasen, ejecuta las siete variantes 5/7 y dos 7/10 (esta segunda serie usa 100.000.000 sats ficticios): cooperativo, vendedor gana, comprador gana, parcial 70/30, falta de cuórum, recepción sin aceptación y timeout. La variante de recuperación usa un reparto 50/50 explícitamente pactado antes de financiar en esta simulación, no es una declaración de culpabilidad ni una regla universal.

El informe de cada caso conserva las pruebas positivas y negativas relevantes, hash de contrato, txids, outputs, comisión y confirmación; un caso cuyo reporte no cuadra falla y detiene los siguientes intentos. El script de escrow también deja su propio reporte sintético bajo results/suite-escrow-.../report.json.

La prueba adicional de pagos Lightning asociados a un arbitraje será un paso explícito independiente: no vuelvas a pagar una factura si su resultado es ambiguo. Consulta el README de la rama para el comando específico.

## Límites

- Tests unitarios exitosos demuestran lo que afirman en condiciones sintéticas; no validan por sí solos flujo integral de dinero.
- No confundir firma válida con verdad material, entrega con aceptación, o pago de arbitraje con custodia segura.
- Los informes no contienen historiales de actores reales ni calculan una probabilidad empírica de fraude.
- La primera prueba de Docker/Bitcoin/Lightning debe ejecutarse efectivamente en un entorno permitido. Si no se ejecutó, no se presenta como PASS.



## Extensión integrada en la rama cypherlab

Además, el runner genera doce expedientes completos (seis escenarios × 5/7 y 7/10) con contrato compartido entre gateway, evidencia, jurado, plantillas Bitcoin firmadas y plan de honorarios. Se crea un outpoint ficticio, jamás se difunde. Los catorce casos independientes de escrow ligado a jurado, y diez planes de remuneración asociados, también dejan informes. Un segundo proceso vuelve a verificar las firmas de cada expediente; no basta con el exit code.

La opción `--core-tx <ruta ejecutable oficial>` compara 26 transacciones candidatas con el decodificador offline `bitcoin-tx` 32.1. La opción `--regtest --escrow-regtest --rewards-regtest` ejecuta la prueba opcional real de pagos de remuneración a siete facturas de un único LND de laboratorio, solamente si la matriz confirmada de escrow pasó. No garantiza siete receptores independientes, no repite pagos ambiguos.

El resumen incluye hashes SHA256 de módulos y versión de las dependencias, incluso si se descargó un ZIP sin historia git. Véase [guía principal](v2-lab-guide.md).

### Progreso y procedencia local (v2.1)

La consola muestra el inicio y cierre reales de cada fase, módulo y escenario, junto con duración y recuentos ya comprobados. No muestra logs crudos, datos de órdenes, comandos ni porcentajes estimados. El progreso va a stderr; las rutas finales se siguen mostrando por stdout.

Cuando `--regtest` ha verificado el setup, el informe añade una única observación de procedencia de los cinco contenedores: imagen configurada, ID local `sha256`, `RepoDigests` de los repositorios esperados y versión del binario observada por RPC. No descarga, inicia ni actualiza imágenes, no repite ningún pago ni cambia la puerta de seguridad. `PARTIAL` significa que falta algún digest/versión o no coincide; `NOT TESTED` significa que no se pudo observar. Es metadato separado del recuento de pruebas y no equivale a firma o auditoría de la imagen.
