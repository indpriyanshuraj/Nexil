# The command line

Only `version` and `lex` exist today. Everything else below is the intended
shape; the table marks what is implemented.

| Command                          | State       |
| -------------------------------- | ----------- |
| `nexil version`                  | implemented |
| `nexil lex <file>`               | implemented |
| `nexil new <name>`               | planned     |
| `nexil init`                     | planned     |
| `nexil run [file]`               | planned     |
| `nexil check`                    | implemented |
| `nexil test`                     | planned     |
| `nexil build`                    | planned     |
| `nexil clean`                    | planned     |
| `nexil fmt [--check]`            | planned     |
| `nexil lint`                     | planned     |
| `nexil lsp`                      | planned     |
| `nexil add/remove/update/audit`  | planned     |
| `nexil inspect --ast/--ir/...`   | planned     |
| `nexil profile run`              | planned     |
| `nexil doctor`                   | planned     |

## Intended behaviour

```bash
nexil run                       # run the project in the current directory
nexil run src/main.kryth        # run one file
nexil run --mode=vm             # force the bytecode VM
nexil build --mode=aot --release
nexil build --target=aarch64-linux-android
nexil check --output-format=json
nexil fmt --style=indent
```

## Rules the CLI follows

- `nexil run` defaults to the VM when no native toolchain is available, and says
  so once instead of failing.
- A hard execution constraint from source or manifest is never silently
  overridden; the command fails with a diagnostic naming the constraint.
- Every command that produces unstable human output has a stable
  `--output-format=json`.
- Colour is disabled when stdout is not a terminal, when `NO_COLOR` is set, or
  when `TERM=dumb`.
- Exit codes: `0` success, `1` user error (diagnostics), `2` toolchain error,
  `101` panic, matching cargo's convention.
