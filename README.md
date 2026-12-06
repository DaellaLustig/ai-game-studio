# AI Game Studio

Entorno de creación de videojuegos asistido por IA.

## Arquitectura

- `protocol`: mensajes compartidos entre módulos.
- `studio`: editor visual (iced).
- `runtime`: ejecución de juegos (Bevy).
- `models`: integración de proveedores de IA.
- `companion`: servicio local de compilación y exportación.

## Estado

Fase inicial: estructura del workspace y protocolo de comunicación.
Los motores gráficos y las integraciones externas se incorporarán
de forma progresiva, después de validar cada etapa.
