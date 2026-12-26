# 63. Does the Forkline connection work with the real Forkline?

25 December 2026 · Forkline's public API and its OpenAPI file of that day, Lab with its fake engine, Chromium, desktop and 390 px · For [0084](../decisions/0084-forkline-on-the-map.md)

## Question

The connector had only run against a made-up Forkline. Does it read the real one right, and can a person set it up and find their agents?

## Setup

A new `lab serve` with data of its own, an account of a person who agreed, and a token with `runners:read` only. Only reading. The connection was set up and allowed through the page. A temporary change to Lab, not committed, wrote down every request and answer, and held back anything that wasn't a `GET`.

**The account had** no foreman run, nothing queued and no running runner, but many that had stopped or failed.

## Result

**What worked:** the token file, the question before allowing, the answers' shapes as far as there were any, the rate limit headers (1,200 a minute, none reached), a wrong token in a second connection ("No connection", and behind "Details" what to do), and `404` for an id that is no run and no task.

**The requests of a look** with nothing open: 5, about half a second. One of them, the newest 100 runners, was about 127 kB, and is asked every 30 seconds while somebody looks.

| Found | Why the fake didn't show it | Now |
| --- | --- | --- |
| Runners that had stopped showed as agents with an unknown state | The list of runners has those that are gone too. The fake had none. | Only those that are pending, starting or running are shown. |
| Opening a runner said "Forkline doesn't know this any more" | No test opened one | Lab reads the runner and says how it stands, and that it can't read what is said on it. |
| Without a product, "Agents on Forkline" seemed to do nothing from Tools or Runs | The tests had a product | The map opens next to Work. |
| The new map stayed outside of the window | The tests only asked whether it was visible. Each workspace counts its panels by itself, and Lab scrolled to one in a hidden workspace. | Lab looks for the panel in the workspace that you see. |
| The form didn't say which scopes the token needs, and the pages about connections spoke of tickets only | | Both say it. |

**Where a person can still be lost:**

- After "Allow", nothing says where the agents are. It is the command "Agents on Forkline".
- A change of the connector, such as with a new version of Lab, asks to allow the connection again without saying that it is because of that.
- With no agents, nothing says that runners that stopped aren't shown.

## Not tested

Nothing that the account didn't have: a foreman run with its workers, its conversation and a long one, an open question, tasks, queued work, a running runner, a run below a conversation, and the line about a token that can only read, which is only shown on a conversation of a run. Their shapes were compared with the OpenAPI file only, and no difference was found in the fields that are used. Nothing was sent, so nothing of answering, writing, waking or cancelling. No organization, no `429`, no real network failure.

## What follows

Step 23b stays untried for everything that needs a foreman run. It takes an account with one.

## Repeat it

Set up the Forkline connection with a token that has `runners:read`, run "Agents on Forkline", and compare with `GET /runners/list` of the same token.
