# Privacidad CypherLab v2 — extractor sintético local

**Estado: prototipo aislado, no es un sistema de privacidad de producción.**
Sólo utiliza datos ficticios. No conecta a Nostr, Telegram, un transportista o Bitcoin. No requiere dependencias adicionales a Python 3.12+.

## Ejecutar en Windows desde la raíz de la rama del laboratorio

```powershell
py -3.12 scripts/privacy_v2.py
py -3.12 scripts/privacy_v2.py --show-synthetic-private
py -3.12 -m unittest discover -s tests -p test_privacy_v2.py -v
```

La segunda orden muestra **únicamente** los datos inventados que contiene el script para comparar la vista local con la del jurado y la pública. Nunca se debe suministrar evidencia real a este módulo.
La salida por defecto no imprime esos valores.
El exit code es 0 sólo si todas las comprobaciones del escenario son verdaderas.

## Quién necesita saber qué

| Dato | Comprador / vendedor / transportista, según necesidad | Jurado designado | Nostr público / Telegram |
|---|---|---|---|
| Dirección, contacto, nombre de comprador | Sólo cuando necesario para entrega, nunca anunciar | Excluido por defecto | No |
| Seguimiento y certificado original | Parte/carrier necesarios, local | Sólo comprobación excepcional autorizada cuando indispensable | No |
| Foto/vídeo originales, EXIF, voz, ubicación | Local privado | No por defecto; eventual medio revisado y redactado bajo control del usuario | No |
| Observación seleccionada de menú (precinto, serie, etc.) | Sí | Sí, como afirmación no verificada | No |
| Compromiso criptográfico salado | Sí | Sí, si asignado | No por defecto |
| Identificador fresco de caso y alias único del comprador | Sí | Sí, dependiente del caso | No |
| Reputación comercial del vendedor | Proporcionada mediante su propia identidad Nostr estable | Sólo si necesaria | Eventualmente sí, sin compradores enlazados |
| Métricas | Sí | Sólo las necesarias | Total agregado, en esta demo se suprime si hay menos de 5 casos |

Las marcas `audience` no son permisos técnicos: el receptor debe verificarse y los datos deben cifrarse fuera de esta demo.
La contraparte que conoce la dirección no puede ser obligatoriamente anónima para el vendedor/transportista.
No incluir importes, direcciones Bitcoin, importes de cartera ni timestamps exactos en el dossier por defecto; cuando sean necesarios para la disputa, sólo acceso limitado en el contrato autenticado. La cadena Bitcoin es pública y la asociación de transacciones y metadatos es un riesgo separado.

## Algoritmo y flujo implementado

1. Crear un identificador de caso y un alias de comprador independientes utilizando el generador criptográfico del sistema, cada uno de 256 bits. Nunca derivarlos de email, teléfono, dirección, npub comercial o Telegram ID.
2. Mantener el original en un objeto local en memoria. Nunca serializar el objeto completo ni utilizar `dataclasses.asdict` en él.
3. Elegir tipo de evidencia y observación mediante enumeraciones cerradas. No se admiten campos libres, nombres de fichero, archivos, URLs ni metadatos. No se procesa ni redacta ninguna imagen/vídeo.
4. Generar para cada pieza una sal aleatoria secreta independiente de 32 bytes, junto con un identificador de pieza, también aleatorio. Calcular:

```text
C = SHA256(
    DOMAIN || salt32 ||
    len(context)[4 bytes big-endian] || context ||
    len(original)[8 bytes big-endian] || original
)
context = JSON_canonical([schema, case_ref, evidence_ref, role, kind])
DOMAIN = b"CypherLab/commitment/privacy-v2\x00"
```

5. Exportar **solamente** el descriptor permitido: ref, rol, tipo, observación y compromiso. La sal y el original no salen del objeto; el hash directo de un dato como un seguimiento permitiría ataques de diccionario. La sal secreta impide probar un candidato sin conocerla. Revelar una sal de un secreto de baja entropía permitiría buscarlo; evitar revelaciones salvo necesidad justificada y autorización explícita.
6. Revalidar forma exacta del dossier, tipos, IDs hex de 32 bytes, listas acotadas, observaciones enumeradas, duplicados y autoridad cero. Usar canarios conocidos como una comprobación separada **sólo en el ensayo**.
7. Recepción e inspección permanecen separadas: `claimed_received` no significa `claimed_accepted`. Ninguna afirmación, incluso la de aceptación, tiene autoridad de liquidación (`settlement_authority: false`). El mecanismo de firmas autenticadas del contrato y Bitcoin debe verificar una aceptación separada y todas las autorizaciones relevantes.
8. Una verificación de apertura local prueba que el original suministrado coincide con el compromiso, incluye contexto/rol/tipo/caso y no ha cambiado desde ese compromiso. **No prueba que el original sea verdadero ni que existiera en una hora concreta, ni el origen o calidad de la mercancía.**

El alias del jurado es distinto del identificador Nostr. Una integración posterior debe generar una **clave Nostr real nueva por contrato** mediante el módulo de comercio firmado existente. No reutilizar la clave persistente del comprador; el vendedor puede utilizar su clave comercial de reputación. El alias local no prueba identidad o unicidad humana. La relación privada entre clave y alias no está implementada.

## Canarios ficticios y resultado verificable

Con el flag de demo explícito la sección `local_synthetic_fixture_only` muestra ocho valores inventados. Ejemplos: `CYLAB-CANARY-ALICE-TEST`, `CYLAB-CANARY-TEST AVENUE 987`, `CYLAB-CANARY-TRACK-0000123`, `cylab-canary@example.com`, `CYLAB-CANARY-GPS-00.1234`. Los árbitros sólo deben ver el tipo/coarse status de evidencia y el compromiso. La vista pública debe mostrar `suppressed_under_5` por tratarse de una única operación.

La demo intenta inyectar deliberadamente el objeto privado en el dossier: debe ser rechazado independientemente por la validación del esquema y por la comprobación de canarios. No imprime el objeto adversarial. Los tests también prueban mayúsculas, Unicode normalizado, metadatos anidados, duplicados, tipo incorrecto, manipulación del original, sal y contexto, separación de estados, y que ni la aceptación declarada concede autoridad de liquidación.

**Verificación de esta entrega:** fuentes exactas ejecutadas in-memory con Python 3.12.16 en entorno de sólo lectura (no se escribieron archivos). 25/25 pruebas unitarias, compilación del código, y el CLI con el flag de demo pasaron. Los siete campos booleanos de `checks` fueron true. La ejecución local mediante el repositorio y la integración con los demás módulos requieren verificación independiente.

## Riesgos y trabajo que falta

- No es un motor DLP. La validación no descubre datos personales desconocidos, codificados, fragmentados o incorporados deliberadamente en un campo formalmente válido (un campo de 64 hex puede ocultar datos). Sólo aceptar salida del **constructor local confiable**, no un JSON externo arbitrario. No hay autenticación de los descriptores todavía. Un actor puede mentir en la opción de un menú.
- No hay autorización por rol, acceso cifrado, distribución, persistencia segura, borrado verificable, protección de memoria ni resistencia a análisis de tiempo/red. El censo y las métricas repetidas pueden correlacionarse, incluso con supresión de muestras pequeñas. No publicar por defecto. La vista del jurado no se enviará a Telegram/Nostr público.
- No subir fotos/vídeos con metadatos, etiquetas, ambiente, rostros, reflejos o voz sin un proceso real local revisado. La continuidad de un vídeo aparente no excluye manipulación/IA, un QR de recepción no prueba contenido, un screenshot de una aplicación de paquetería no autentica al transportista.
- Un compromiso no permite al jurado comprobar un original que no recibe. Un hash de una versión redactada tampoco demuestra que derive fielmente del original. Se necesita una evidencia selectivamente revelable emitida por una fuente verificable o un control independiente excepcional. Si no puede obtenerse evidencia suficiente sin exponer información desproporcionada, el jurado deberá declarar inconclusión y usar la salida no acusatoria previamente pactada.
- No almacenar secretos reales en código, pruebas, logs o resultados. En producción, cifrado en cliente con destinatarios específicos y revisión de necesidad de acceso; ninguna clave privada se entrega al operador. Un árbitro que vea datos puede copiarlos: la defensa primaria es no dárselos.
- No hay anonimato absoluto, ni pruebas de no-Sybil ni reputación validada en este módulo. Las fianzas no autorizan la exposición de datos. No hay resolución de fondos, firma real, conexión a nodo, ni comprobación de delivery carrier.
- Fuentes técnicas que conviene consultar durante integración: [NIP-01](https://github.com/nostr-protocol/nips/blob/master/01.md), [NIP-17](https://github.com/nostr-protocol/nips/blob/master/17.md), [NIP-44](https://github.com/nostr-protocol/nips/blob/master/44.md) y [W3C VC Data Model](https://www.w3.org/TR/vc-data-model/). Sus implementaciones deben verificarse antes de prometer interoperabilidad.

