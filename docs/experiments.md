# Misiones y registro de pruebas

**Pruebas de protocolo: NOT TESTED.** El modelo económico offline se ha ejecutado y comprobado; no ejecuta Bitcoin/LND. Todo protocolo debe probarse únicamente en Regtest privado con datos sintéticos.

| ID | Hipótesis | Prueba | Criterio de aceptación |
|---|---|---|---|
| LN-01 | El pago multisalto es viable | Buyer → Router → Seller, factura 10k sats | Éxito y cambio de balances coherente con importe + comisión |
| LN-02 | Falta de liquidez produce fallo seguro | Solicitar una factura mayor que liquidez efectiva, sin rutas alternativas | No se liquida el pago; sin pérdida del principal; registrar motivo |
| LN-03 | Un router offline impide única ruta | Detener Router, intentar pago pequeño, restablecer y reintentar con nueva factura cuando proceda | Primer intento falla/no liquida; segundo funciona si estado lo permite |
| LN-04 | La red persiste tras reinicio controlado | Detener y arrancar red existente | Identidad de nodos, canales y balances permanecen |
| HTLC-01 | Un hold invoice no debe inmovilizar fondos indefinidamente | Crear/finalizar o cancelar una factura de prueba con vencimiento y registrar estado | Resolución prevista; sin saldo retenido inesperadamente; depende de versión/API |
| REP-01 | El PoW aumenta coste de spam | Comparar generación de eventos de prueba a dificultades conocidas | Medir coste/latencia y coste para usuario honesto; no confundirlo con prueba de identidad |
| ECO-01 | Garantías bilaterales pueden limitar pérdida | Simulación contable con actor honesto y atacante | Conservación de saldos; pérdidas acotadas; registrar falsos positivos e incentivos |
| ARB-01 | El cuórum limita certificados contradictorios | Comparar 2/3, 4/5, 5/7, 7/10 y árbitro único; intersección combinatoria | Distinguir intersección, captura, bloqueo y consenso efectivo; no confundir con BFT implementado |
| ARB-02 | Una mayoría puede equivocarse | Pruebas de evidencia ambigua y colusión | No equiparar mayoría a realidad; documentar mecanismos de apelación |
| DLC-01 | Varios atestadores pueden condicionar liquidación | Lectura, diseño formal y futura prueba regtest de outcomes | No liberar fondos fuera de outcomes pactados; vencimiento y refund definidos |

## Formato para una prueba

```text
ID:
Fecha y versión:
Equipo / entorno / red: personal, regtest
Hipótesis:
Precondiciones:
Pasos ejecutados:
Saldos de prueba antes:
Saldos de prueba después:
Evidencia (sin credenciales):
Resultado: PASS | FAIL | NOT TESTED
Limitación / interpretación:
Siguiente acción:
```

### Comparación de garantías

Solo unidades ficticias; no establecer porcentajes definitivos hasta medir coste del comerciante, riesgo del comprador, probabilidad de arbitraje falso, inmovilización y coste de apelación. Sin castigar opiniones minoritarias por discrepar. Si los datos no permiten resolver la disputa, abstenerse/escalar según reglas acordadas.

## Modelo económico ejecutable

Ver [economics.md](economics.md) y [arbitration-research.md](arbitration-research.md).
Los CSV comparan garantías para comprador y vendedor, costes de honorarios y oportunidad,
selección Sybil, captura/colusión, disputas fabricadas, disponibilidad y resultados de
evidencia binaria con hipótesis sintéticas. La liquidación de principal es un cálculo,
no una PSBT firmada. Los escenarios correlacionados, selección real y apelaciones siguen
pendientes de implementación. No permitir pasar un modelo matemático como un E2E.

