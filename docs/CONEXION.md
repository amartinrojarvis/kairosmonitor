# Conexión y modelos

## Kairos

Introduce la URL base (`http://kairos:8787`) o la URL completa de métricas (`http://kairos:8787/api/metrics`). Pulsa **Probar conexión** y después **Guardar**. El monitor descubre los nombres de modelo en los servicios y en el rendimiento publicado por Kairos. No es necesario configurar `vllmcritic` ni otro identificador manualmente.

Se excluyen servicios detenidos y alias que apuntan a otro servicio, y se eliminan duplicados. El rendimiento mostrado corresponde al servicio asociado por Kairos a `vllmThroughput`, no a una suma inventada de todos los modelos.

## Perfiles de Dash y actividad creativa

El panel utiliza `modelFamilies` si ya viene en las métricas. En los servidores Dash con `creative.version = 1` o `trialTelemetry`, si falta ese bloque se consulta `/api/model-families/status` con el mismo origen y prefijo de `/api/metrics`. Solo se inicia durante una lectura del panel abierto o una captura del panel en vivo. Comparte trabajador, sesión y temporizador. El límite es 128 KiB y el plazo es de un segundo. Se conserva solo el estado resumido durante 10 s, incluidos fallos. Si cambian el origen, el motor observado, el modelo, la disponibilidad o la sesión creativa, se invalida la caché. Los fallos de esta consulta no impiden ver los recursos del equipo.

| Perfil | Señal que lo confirma |
| --- | --- |
| ULTRA | DeepSeek activo o Hy4.1 listo con ruta |
| MAX | Flash Next confirmado por el motor observado o NemoChonk listo con ruta |
| PRO | Glimmer o Qwen 4 listos con ruta |
| CREATIVO | Controlador en estado activo o manual con modo efectivo `creative`, sin simulación, cierre ni incidencia |

El widget consulta el estado y nunca inicia o detiene motores. Un perfil preparado no se marca como activo. Un conflicto impide seleccionar el perfil. La presencia de ComfyUI o Voz por sí sola no activa Creativo.

El estado de Glimmer procede de `creative`. Las colas y la voz se leen de `audiovisual` y se comprueba la vigencia de cada sonda con `ageMs` y `ttlMs` al procesar o dibujar la muestra. No se consultan directamente los puertos de ComfyUI ni se crean temporizadores para animar el panel. Las gráficas usan el historial local acotado de `tps` y `prefillTps`. Las lecturas de entrada o de prefill completado se rotulan por separado.

## Uso semanal de GPT / Codex

Para un endpoint que termine en `/api/metrics`, se consulta también `/api/chatgpt/usage-limits` conservando el mismo origen y prefijo. La fuente es la de Kairos Dash: `weeklyUsage` o la ventana semanal más próxima a 10080 minutos en `rateLimits`. `weeklyPace` aporta los días y el inicio/reinicio del ciclo para calcular el presupuesto proporcional exacto. Sin serie semanal se conserva el porcentaje oficial y se indica que no hay serie.

El porcentaje representa uso semanal, no GPU ni tokens de los modelos locales. Las lecturas auxiliares tienen una caché en memoria de 15 segundos, incluso cuando fallan, y usan el mismo trabajador y los límites HTTP existentes. Un error de esta fuente no convierte la telemetría de hardware en un fallo. La sesión de Codex se mantiene en Kairos; el monitor no lee credenciales ni ejecuta `codex login`.

## Servidores compatibles con OpenAI

Utiliza la URL base, `/v1` o el endpoint completo `/v1/models`. Por ejemplo, `http://servidor:8000/v1`. Una ruta como `https://servidor/proxy/v1` conserva el prefijo y consulta `https://servidor/proxy/v1/models`.

El catálogo debe contener un array `data` con identificadores `id` de modelo. Un catálogo vacío válido se muestra como una conexión correcta sin modelos activos. Los nombres son los publicados por el servidor; la prueba no garantiza que una inferencia posterior tenga éxito.

La app muestra el catálogo en el panel y su cantidad en la barra. `/v1/models` no proporciona telemetría de hardware ni rendimiento de inferencia, por lo que no se presentan GPU, RAM o tokens/s como ceros. Para obtenerlos usa Kairos. La app no instala ni arranca modelos.

## Qué comprueba el botón

La prueba lee la URL y el tiempo de espera editados, realiza una consulta HTTP y valida la respuesta. No guarda cambios, envía prompts ni modifica el servidor. **Guardar** aplica la conexión al monitor; **Cancelar** conserva la anterior.

La operación se ejecuta fuera del hilo de interfaz y comparte el trabajador y la sesión del monitor. Puede esperar a que termine una lectura en curso. La detección de una URL base puede requerir dos peticiones sucesivas: primero `/api/metrics`, después `/v1/models` si el primero responde 404/405 o su contenido no es compatible. El timeout se aplica a cada petición. Una URL explícita se consulta tal cual.

Una vez detectado el endpoint se reutiliza. Volver a pulsar **Probar conexión** fuerza su detección. Si modificas la URL mientras llega la respuesta, el formulario pide probar la nueva dirección para evitar mostrar un resultado de otra URL.

## Diagnóstico

| Mensaje o síntoma | Comprobación |
| --- | --- |
| Tiempo de espera agotado | Comprueba dirección, puerto, red/Tailscale y disponibilidad. Si el servidor responde lentamente, aumenta el tiempo de espera y repite la prueba. |
| HTTP 401/403 | El endpoint necesita autorización. Esta versión no incorpora configuración de claves API; conserva la protección del servidor. |
| HTTP 404/405 | Comprueba la ruta. Con proxies utiliza `/prefijo/v1` o la ruta completa de métricas/modelos. |
| JSON inválido o sin métricas | La URL podría devolver una página HTML o un formato distinto. Utiliza el endpoint de la API. |
| Respuesta superior a 2 MiB | La respuesta supera el límite de memoria de la app. Utiliza un endpoint cuyo catálogo o telemetría quepa en ese límite. |
| Sin modelos activos | Puede ser un catálogo vacío o servicios detenidos. Comprueba qué publica el servidor. |
| Conecta en un Mac pero no en otro | Comprueba que ambos tienen acceso a la misma red y pueden resolver el nombre del servidor. |

La app conserva los ajustes y la URL localmente; no tiene un servicio externo de sincronización. Las consultas se envían al servidor configurado. El campo **Dashboard** es independiente y se abre con el botón correspondiente o con clic derecho en la barra.
