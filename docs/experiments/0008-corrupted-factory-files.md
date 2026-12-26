# 8. Does the factory checker survive broken files?

23 December 2026 · `lab check`

## Question

People and agents will write factories by hand. Does the checker always explain the problem instead of crashing?

## Result

- 3,000 randomly damaged copies of the example files caused no crash.
- For ordinary mistakes it gives the file, the line, the problem and the closest valid name.

```
factories/feature/factory.yaml:9: The outcomes of stage `build` have to be `passed` and `failed`, because commands decide them.
  Did you mean `failed` instead of `faild`?
```

- A YAML syntax error hides the other mistakes in the same file.

Choices made on the way:

| Choice | Why |
| --- | --- |
| `saphyr-parser`, reading events | It gives the line of every value, which good messages need |
| Every value stays text | `on`, `yes` and `no` are ordinary names |
| YAML aliases and tags are rejected | They make a short file hard to read |
| Money in exact millionths | No rounding errors in limits |

## Repeat it

The mistakes and their messages are tested in `crates/lab-factory/tests/mistakes.rs`. The random damage was a one-off script: change, delete or repeat random bytes and lines in `examples/`, and run `lab check` on the result.
