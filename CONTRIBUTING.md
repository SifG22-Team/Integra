# Colaborar con Integra

Gracias por querer echar una mano. Se puede ayudar sin programar: abre una
[incidencia](https://github.com/SifG22-Team/Integra/issues) con la cuenta que falla, lo que sale
y lo que debería salir. Una cuenta mal resuelta es lo más importante que nos puedes contar.

## Compilar

Hace falta [Rust](https://rustup.rs) y, en Windows, las herramientas de C++ de Visual Studio.

```sh
cargo run --release              # abre el programa
cargo test --workspace           # todos los tests
cargo clippy --workspace --all-targets
```

El programa queda en `target/release/integra.exe`, un solo archivo.

## Cómo está hecho

- `crates/integra-core`: el motor (sin interfaz). Lee, simplifica, deriva, integra, resuelve…
- `crates/integra-app`: el programa, con [egui](https://github.com/emilk/egui).
- `docs/MANUAL.md`: el manual. La ayuda del programa (F1) sale de `help.rs`.

## Antes de enviar un cambio

- El código, los comentarios y los mensajes van **en español**.
- Integra prefiere decir «no sé hacerlo» a dar un resultado dudoso: si una regla nueva solo vale
  a veces, tiene que comprobarlo o no aplicarse.
- Cada arreglo lleva su test, con un resultado conocido o comprobado con números.
- `cargo test` pasa y `cargo clippy` no da avisos.
- Una orden nueva necesita su entrada en `help.rs`, con un ejemplo (los tests los calculan todos).

Lo que envíes se publica con la misma licencia que el resto, la [GPL-3.0](LICENSE).
