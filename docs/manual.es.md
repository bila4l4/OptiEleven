# Manual de OptiEleven

Lo que no cabe en el [README](../README.es.md): actualizaciones, permisos, línea de comandos y desinstalar. [English](manual.md)

## Si vienes de la 2.9

No tienes que hacer nada. La 2.9 se actualiza sola a la 3.0, y si la 3.0 no se abre en tu PC, vuelve la 2.9. La 3.0 puede deshacer los cambios que hizo la 2.9, y conserva tus medidas y tu clave de Claude.

## Actualizaciones

OptiEleven busca una versión nueva una vez al día, la prueba sin que se vea y la instala cuando cierras la ventana. Si la versión nueva no se abre, te quedas con la que tienes. Se quita en **Configuración** > **Actualizarse sola**.

## Un solo aviso de administrador

La ventana no tiene permisos de administrador. Los cambios los hace otro programa, `OptiEleven-Admin.exe`, que solo acepta una lista cerrada. Windows pregunta al instalar. Después, una tarea del Programador de tareas abre ese programa sin preguntar.

Para que pregunte en cada cambio, activa **Configuración** > **Pedir permiso cada vez**. Si tu Control de cuentas de usuario está en **Notificarme siempre**, OptiEleven lo respeta y no crea la tarea. [SECURITY.md](../SECURITY.md) explica qué significa (en inglés).

## Línea de comandos

```text
OptiEleven-Console --status                        el estado de cada ajuste, no cambia nada
OptiEleven-Console --preset recommended|advanced   activa lo que está apagado (como administrador)
OptiEleven-Console --profile perfil.json           el archivo que guarda Configuración (como administrador)
```

El programa está en `Archivos de programa\OptiEleven\app`. No pregunta nada, deja fuera lo que no tiene vuelta atrás y no cambia nada si Windows no puede crear un punto de restauración. Cierra antes la ventana. Responde 0 si todo fue bien, 1 si no pudo empezar, 2 sin punto de restauración y 3 si falló un ajuste.

## Desinstalar

Antes, deshaz desde **Deshacer cambios** los ajustes que quieras recuperar: al quitar la app se quedan como están. Después ve a Configuración > Aplicaciones > Aplicaciones instaladas > OptiEleven > **Desinstalar**. Tus preferencias, claves y medidas también se borran.

El historial y las copias para deshacer se quedan en `%ProgramData%\OptiEleven` y `%ProgramData%\OptiEleven.secure`, para que otra instalación pueda deshacer. Borra esas dos carpetas si no las quieres.
