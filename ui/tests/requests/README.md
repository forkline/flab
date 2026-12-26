# Requests for tools

Eight things that a person could ask an agent for, and what a good answer has to have. They show how good the guide for agents is (`crates/flab-core/src/tools/guide.md`).

| In a folder    |                                                                                                   |
| -------------- | ------------------------------------------------------------------------------------------------- |
| `request.yaml` | The words of the person, and what is looked at. The fields are in [`judge.ts`](../core/judge.ts). |
| `answer/`      | One good answer, for the tests of the program that judges. No model ever sees it.                 |
| `before/`      | The tool that the person has, if it should change                                                 |

Everybody gets the same runs and products to look at, from [`samples.ts`](../core/samples.ts), and programs that only pretend, such as `kubectl`.

The normal tests use no model. To ask a real one, see what would happen first:

```sh
pnpm ask-a-model
```

It starts nothing without `--start`. Then it asks your own engine with your account, one request after the other, and that can cost money. Without anything else, it takes the engine and the model from your own settings of Flab. `--engine` and `--model` choose others, and the names of requests ask only for those.

The program can't judge everything. It doesn't see whether a tool is beautiful or its words are good, so look at the results yourself too.
