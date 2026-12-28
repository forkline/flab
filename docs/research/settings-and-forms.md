# Settings and forms of others

Read on 28 December 2026 · Led to [how forms are made](../design/README.md#forms) and to a change in [0102](../decisions/0102-first-start-without-a-tour.md#setup-and-settings-share-nothing)

## What it means for Flab

- **A line that opens, with at most one control on it,** instead of a row of buttons for each thing.
- **Two levels, not three.** What most people need is there, and the rest is one press away under a name that says what it is.
- **Begin with what people want to see,** such as "My issues", and not with a filter.
- **Say what is wrong beside the field,** not in a bubble. Ours came from the browser, covered the help of the field and hung at the edge of the window.
- **An example stays below the field.**
- **Settings are in parts with names,** and a part is short.

## What we read

| Source | What it says | What we do with it |
| --- | --- | --- |
| [GNOME, boxed lists](https://developer.gnome.org/hig/patterns/containers/boxed-lists.html) | A row has one or two controls at most. An arrow marks a row that leads somewhere, and a row can open to show more. | `Row`: a name, what it is now, an arrow. All buttons are inside. |
| [GNOME, writing style](https://developer.gnome.org/hig/guidelines/writing-style.html) | The fewest words that keep the meaning. An ellipsis only where more is asked before something happens. | The rules for words, and "Allow…" |
| [NN/g, progressive disclosure](https://www.nngroup.com/articles/progressive-disclosure/) (2006) | What is needed often is on the first display. More than two levels usually confuse. The name of what leads on has to say what comes. | "More options" and "Details", and nothing below them |
| [NN/g, errors in forms](https://www.nngroup.com/articles/errors-forms-design-guidelines/) (2019) | Next to the field, in words, easy to notice, and not only in a tooltip. | `novalidate`, and the words below the control |
| [NN/g, placeholders](https://www.nngroup.com/articles/form-design-placeholders/) (2014) | A hint inside the field is gone when it is needed, and can be taken for a value. | "Such as …" below the field |
| [VS Code, settings](https://code.visualstudio.com/api/ux-guidelines/settings) | Give a default, a clear short description, and no long ones. | One line of help |
| [Zed, configuring](https://zed.dev/docs/configuring-zed) | An editor with parts and a search, over a file that can also be written by hand. | Parts, and the file named behind "Details". No search yet: there are six short parts. |
| [Raycast, GitHub extension](https://github.com/raycast/extensions/tree/main/extensions/github) and [its preferences](https://developers.raycast.com/information/manifest) | Commands are called "My Issues" and "My Pull Requests". A preference has a title, a description, a default, and whether it is required. | `offers` in a connector |
| [GitHub Desktop, first start](https://docs.github.com/en/desktop/installing-and-authenticating-to-github-desktop/setting-up-github-desktop) | Install, sign in, name and email for Git, and then the theme and an editor if somebody wants. | Git's name is a step, and what isn't needed stays out of Setup |
| [NN/g, ten heuristics](https://www.nngroup.com/articles/ten-usability-heuristics/) | Words of the person, recognition rather than recall, no information that is rarely needed. | The names of the fields |

These are advice from experts and from makers of tools, not measurements of a tool like ours.

## Not read

The page of Linear about its GitHub integration gave no text, and Vercel's page about importing a repository led to a general one. We found no study of settings in tools for developers.
