# Starting something by itself

Say first what Flab does today, so that nobody thinks something runs when it doesn't:

- **Automations of a product aren't started yet.** You can write them into `product.yaml`, and `flab check` reads them, but this Flab starts nothing from them. That comes later.
- **The person's own end of the day** starts a conversation with a message at a time, such as 17:30, while the computer is awake and Flab runs. It needs no product and no factory. Only the person can set it, on Flab's page: the command `eod`. It isn't kept in this folder. You can write the message for them to paste.
- **What another system starts**, such as a schedule of a CI, stays there. A line in `product.yaml` declares it. Flab only shows it, and starts nothing.

## Automations in product.yaml

An automation of a product has `factory` (`<name>@<commit>`), `when` and `overlap`, all three.

- `when` is an `event`, such as `github/issue.opened`, with optional `labels`; or a `schedule` of five cron fields with a `timezone`, such as `Europe/Madrid`. Never both.
- `overlap` says what happens while the run before still works: `queue` starts it afterwards, `skip` doesn't start it.

One that starts elsewhere has `elsewhere` (its page, `https`, without a user name, password or token), `title`, `starts` (in your own words) and optionally `branches` (how its branches begin).

## Good practice

- **`overlap`, chosen on purpose.** `skip` for work that does the same again next time, `queue` for events where each one matters.
- The factory that it starts has **limits** on `visits`, `cost` and `time`, **checks**, and **a person who decides** before anything ships.

## An example

<!-- files -->

## Check

Run `{program} check .` in the Flab repository. It reads every factory, product, tool and connection, and says what is wrong with its line.
