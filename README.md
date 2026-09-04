# reg2ex

RegEx Exercise: TUI app to practice regular expressions

Built with [Ratatui](https://ratatui.rs)

![Example Usage](./assets/example.png)

## Usage

### Build and run

```sh
cargo build --release
./target/release/reg2ex
```

Or run directly with Cargo:

```sh
cargo run
```

### Shuffle task order

To shuffle the task order, use the `-s` flag:

```sh
./target/release/reg2ex -s
```

With Cargo:

```sh
cargo run -- -s
```

## License
[MIT](./LICENSE)
