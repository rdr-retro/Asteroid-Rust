# NotifyDemo (app de prueba)

App mínima compilada para demostrar la barra de notificaciones
blanca clásica y la cortina del port. **No es una app del corpus**:
publica dos notificaciones como cualquier app Android 2
(`Notification` + `setLatestEventInfo` + `NotificationManager.notify`),
una con `FLAG_AUTO_CANCEL` y `PendingIntent` a sí misma, otra
`FLAG_ONGOING_EVENT` que sobrevive al Clear.

Fuente en smali (sin dx/aapt en el host): `NotifyDemoActivity.smali`.
Construir: `python3 build.py <java> <smali.jar> NotifyDemo.apk`
(el manifest binario lo codifica `build.py`).
