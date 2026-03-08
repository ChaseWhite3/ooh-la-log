# oLogs

CLI + helper scripts for working with ologs and generating Coq artifacts.

## Prerequisites

- Rust toolchain (`cargo`, `rustc`)
- Optional: Coq (`coqc`) for checking generated `.v` files
- Optional: VS Code for `.olog` syntax highlighting extension

## Build and run

From the repo root:

```bash
cargo build
```

Run the CLI directly:

```bash
cargo run -- check validations.olog
```

Run the interactive helper menu:

```bash
./ologs.sh
```

## Common commands

Validate an olog file:

```bash
cargo run -- check validations.olog
```

Generate structural Coq file:

```bash
cargo run -- coq validations.olog --output validations_structure.v
```

Generate query-based Coq data file (interactive; needs OpenSearch):

```bash
cargo run -- query validations.olog --url http://localhost:9200 --output results.v --soundness soundness_v2_3
```

Generate soundness template (interactive; needs OpenSearch):

```bash
cargo run -- soundness validations.olog --url http://localhost:9200 --output soundness_v2_3.v
```

## Coq workflow

After generating/updating Coq files:

```bash
coqc validations_structure.v
coqc soundness_v2_3.v
coqc results.v
```

If VS Code shows `Unable to locate library ...`, open this folder as the workspace root:

- `/{PROJECT_DIR}`

The `_CoqProject` file in this repo is set up for local compilation order.

## VS Code `.olog` syntax highlighting

The local extension source is in:

- `/{PROJECT_DIR}/vscode-olog-syntax`

Install from the packaged VSIX:

```bash
code --install-extension /{PROJECT_DIR}/vscode-olog-syntax/olog-syntax-0.0.1.vsix
```

If you need to rebuild the VSIX:

```bash
cd vscode-olog-syntax
npx @vscode/vsce package
```

Then install the generated `.vsix` using either `code --install-extension <path>` or VS Code’s `Extensions: Install from VSIX...`.
