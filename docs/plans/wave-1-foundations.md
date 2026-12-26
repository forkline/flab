# Wave 1: foundations

Step 1 is separate from 2 and 3, so the core and the interface are built at the same time.

## Step 1. Core

**Result:** `flab` keeps history, has a local API and starts runs. **Done.** What it settled is in [decision 23](../decisions/0012-record-before-acting.md#the-core-keeps-no-state-in-memory).

**Builds on:** `flab_runner::run::{create, resume, answer, cancel, inspect}`, which already runs whole factories, and `flab_factory`, which reads the files.

| Part | What |
| --- | --- |
| Storage | A new crate, `flab-core`, with SQLite for work items and runs, and numbered migrations. The run folder stays the source of truth, and the database can be rebuilt from it. |
| Folders | Flab's data goes to the XDG data folder, or to `FLAB_DATA_DIR` |
| Repositories | A private mapping from a repository in `product.yaml` to a path on this computer |
| Versions | Reads `feature@4f1c2ab` from Git at that commit, and records the commit in the run |
| Runners | One process per run. It goes on when the core exits, and is found again when the core starts. |
| API | HTTP and JSON on `127.0.0.1`. Work items, runs, answers, cancel, resume, evidence, and events since a cursor. |
| Protection | Checks `Host` and `Origin`, and asks for a random token that only the user can read |
| Operations | In one place, independent of HTTP, because step 11 offers them over MCP |
| Commands | `flab serve`, `run`, `list`, `show`, `answer`, `cancel`, each with `--json` |

**Tests:** a whole flow through the API and the commands; restarting the core while a run works and while one waits; rebuilding the database; reconnecting to events; the same request sent twice; wrong token, origin and host; paths that try to leave the evidence folder; a run folder with a cut record.

**Done when:** `flab run billing "Fix the rounding"` starts a run, `flab list` shows it after a restart, and `flab answer` finishes it.

## Step 2. Themes and shell

**Result:** Flab's page with side navigation, workspaces and four themes. **Done.** What it settled is in [decision 24](../decisions/0018-layouts-and-themes.md#how-it-reaches-a-tool), [decision 26](../decisions/0014-isolated-tools.md#a-tool-passes-on-ctrlk-and-only-while-it-has-the-keyboard) and the [theme file](../design/README.md#the-theme-file).

**Builds on:** `ui/shell`, which already isolates tools, and the [theme values](../design/README.md#theme-values).

| Part | What |
| --- | --- |
| Theme | YAML becomes CSS variables. The shell uses them and sends them to every tool, replacing today's `theme.css`. |
| Choice | Follows the system between Paper and Night. A setting fixes one, or picks Ink or Blueprint. |
| Typefaces | Shipped with Flab. A tool can't load anything from the network. |
| Navigation | Today, Work, Runs, Factories, Tools. Side by default; top, narrow bar and dock as a setting. |
| Workspaces | Each is a layout of slots, written by hand for now. Step 18 makes them editable. |
| Phone | Bottom navigation with Today, Work and Runs. One panel at a time. |
| Keyboard | Every control reachable, visible focus, and a command palette with the first few commands |

**Tests:** theme changes reach open tools without a reload; contrast of every pair of text and background in every theme; no sideways scrolling at 390 px; keyboard only.

**Done when:** the shell with the existing run list and viewer looks right in four themes, on desktop and at phone width, next to the [prototypes](../design/README.md).

## Step 3. Blocks

**Result:** the pieces that panels and tools are made of. **Done.** They are described in [Blocks](../blocks.md). What it settled is in [decision 28](../decisions/0028-shape-of-blocks.md) and [decision 29](../decisions/0028-shape-of-blocks.md#charts-group-colours-and-markdown), and the speed in [experiment 12](../experiments/0012-blocks-speed.md).

| Block | Shows | Needs |
| --- | --- | --- |
| `table` | Rows with columns, sorting and a selection | Virtual scrolling for 10,000 rows |
| `list` | One line and a quiet second line, with a state and up to two actions | |
| `number` | One value with a label and a comparison | "Unknown" as a value of its own |
| `bars` | Values by group, or a share of a limit | A limit's bar shows its share |
| `line` | Values over time | Gaps for missing data |
| `timeline` | Things with a start, an end and a state | |
| `status` | A word with a colour, never only the colour | |
| `text` | Markdown, without raw HTML | |
| `log` | Lines as they arrive | Follows the end until you scroll up |
| `diff` | Files with added and removed lines | Came from the run viewer |
| `form` | Labelled fields, with what is wrong next to each | |
| `stages` | A factory as a drawing, with the state of a run on it | Generated from the YAML |

- Blocks are plain functions in `@forkline/flab-tool` that take data and options. They need no framework.
- Each one has a loading, an empty and an error state. An error says what happened and what to do.
- Charts follow the theme. Colours for groups differ from the colours for states.

**Tests:** one page shows every block in every theme and every state. It's also the reference for people who make tools.

**Done when:** the run viewer is rebuilt from blocks, and its tests and speed are as before. See [experiment 3](../experiments/0003-frames-speed-and-network.md).
