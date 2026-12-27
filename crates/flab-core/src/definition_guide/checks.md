# A product's checks and repositories

A product is the file `products/<name>/product.yaml` in the Flab repository. `name` has to be the name of the folder.

| Field | What it is |
| --- | --- |
| `name` | The name of the folder. Letters, digits, `-` and `_` |
| `repositories` | Addresses with the host, such as `github.com/acme/billing`, never with a password or a token |
| `checks` | `name: command`. Factories ask for checks by name |
| `factory` | The factory used unless another one is chosen, `<name>@<commit>` |
| `automations` | See the guide about `automation` |

A product is read as it is now, without a commit, so your change counts at once.

Runs work only on a product with one repository. Where that repository is on this computer is in Flab's own settings, not in this folder. Don't read or change those: the person adds a folder under "Setup" on Flab's page. To read the code of a product, ask the person for its folder.

## Good checks

- **The commands that CI runs too.** Look at the `justfile`, `Makefile`, `package.json`, `Cargo.toml` and the files of the CI, and use what is there. Never make up a command.
- **They take minutes, not hours**, and end by themselves: no watch mode, and no questions.
- A run checks in a new copy of the repository, without ignored files such as `node_modules`. So a check has to work from a fresh clone, as in CI.
- A few checks with plain names, such as `test` and `lint`. Factories name them, so keep the names the same across products.
- No secret in a command.

## An example

<!-- files -->

## Check

Run `{program} check .` in the Flab repository. It reads every factory, product, tool and connection, and says what is wrong with its line.
