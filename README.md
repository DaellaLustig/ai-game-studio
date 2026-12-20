# AI Game Studio

Estudio open source y Rust-first para diseñar, generar y ejecutar videojuegos
con asistencia de IA. La dirección del producto es una alternativa AI-native
a herramientas como Unity Spark; no pretende ser compatible con Unity.

## Arquitectura actual

- `protocol`: contratos compartidos, `GameSpec`, runtime y diagnósticos.
- `studio`: editor Iced compilado a WebAssembly con Trunk.
- `runtime`: prototipo de runtime Bevy/WebAssembly (actualmente orientado a 2D).
- `models`: tipos y capa común para proveedores de IA.
- `companion`: servicio Rust/Axum local, persistencia SQLite, gestión de
  proyectos, generación con Ollama y publicación del GameSpec al Runtime.
- `iced-markdown-editor`: editor Markdown Rust reutilizable integrado en Studio.

La aplicación y sus módulos de primera parte están escritos en Rust. Los
proveedores de IA, el navegador, el sistema operativo y los drivers gráficos
son dependencias externas.

## Estado del prototipo

El workspace ya incluye editor, Companion, CRUD de proyectos, carpetas físicas
independientes con Git, generación inicial de `GameSpec` mediante Ollama y un
Runtime jugable de alcance limitado. Como primera prueba vertical, la petición
“quiero un juego del tipo 2048” ahora genera un modo 2048 en Rust, y Bevy dibuja
y ejecuta el tablero 4×4, sus fusiones, puntuación, victoria/derrota y reinicio.
No hay todavía paridad con un motor generalista: el editor 3D, la edición
completa de escenas, generación multimodal, agentes coordinados, QA autónomo y
exportación siguen pendientes.

El contrato `GameSpec` se valida antes de persistirlo, publicarlo al Runtime,
devolverlo desde la generación o cargarlo en el Runtime. La primera iteración
del Runtime respeta escala y nombres, conserva tipos de interacción conocidos y
renderiza tipos de entidad desconocidos como objetos genéricos; aún no interpreta
arbitrariamente los componentes ni los assets.

## Desarrollo

```sh
cargo check --workspace
cargo test --workspace
```

Para servir Studio y Runtime en desarrollo, consulta los `Trunk.toml` y scripts
de cada crate; Companion sirve los artefactos compilados desde sus directorios
`dist`.

## Roadmap inmediato

1. Recompilar y validar la vista previa WebAssembly en un navegador con WebGL.
2. Hacer que Runtime consuma escenas y componentes de forma más general, no
   solo las convenciones del prototipo 2D y el modo 2048.
3. Completar la gestión de assets y la edición visual de escenas.
4. Evolucionar la generación de un resumen inicial hacia tareas de agentes
   revisables y cambios incrementales en proyectos.
