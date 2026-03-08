# Olog VS Code Syntax Extension

This folder contains a local VS Code extension that adds syntax highlighting for `.olog` files.

## Install locally

Package and install from this folder:

```bash
cd vscode-olog-syntax
npx @vscode/vsce package
code --install-extension ./olog-syntax-0.0.1.vsix
```

If your `code` shell command is not installed, use:
1. `cd vscode-olog-syntax`
2. `npx @vscode/vsce package`
3. In VS Code, run `Extensions: Install from VSIX...` and select the generated `.vsix` file.

## Included highlighting

- Olog declarations: `type`, `instance`, `aspect`, `fact`, `path_a`, `path_b`, `coq`, `end`
- String literals in quotes
- `#` comments
- Arrow and assignment operators (`->`, `:`)
- Embedded Coq block keywords between `coq ... end`
