# 56. Does OpenCode's first turn always have Lab's server?

24 December 2026 · OpenCode 2.6.6 over ACP, a fake model, Linux 6.18 · For runs, [0031](../decisions/0031-operations-for-agents.md)

## Question

In 2 of 32 runs on a busy machine, the first request to the model of a test with the real OpenCode
didn't have the instructions of Lab's MCP server. The later requests had what they should. Can Lab
send a prompt before OpenCode knows Lab's server?

## Setup

A run with one worker. Two delays, both in processes of the test itself and none from load:

- Lab's MCP server starts 3 s late. A small program between Lab and OpenCode rewrote the command in
  `session/new`.
- OpenCode's start takes 6 s longer: a plugin in the temporary home folder that waits in `setup`.

Every request to the model was searched for the instructions of Lab's server. One run after the
other.

## Result

| Server late | OpenCode slow to start | Runs | First request with Lab's instructions |
| --- | --- | --- | --- |
| no | no | 2 | yes, in both |
| 3 s | no | 6 | yes, in all |
| no | 6 s | 10 | yes, in 9. In one, no request had them |
| 3 s | 6 s | 12 | no, in all |
| 3 s | 6 s, and `session/prompt` held back 9 s | 3 | yes, in all |

In 9 of those 12 runs the turn had two requests, one after a short command, and neither had the
instructions. In the other 3 the command took 8 s: the first request didn't have them, and the two
after it did.

So a turn can begin without Lab's server: its instructions and its two operations. They come with a
later request, once the server has connected.

**Why, as far as the program of OpenCode shows it.** `session/new` adds the server and normally
waits until it has connected, up to 30 s. When OpenCode is still starting, the first build of its
list of servers connects them without anyone waiting. A turn then waits for a server until 2 s
after its connection began, and goes on without it. This was read in the minified program, not
seen in a trace.

## What follows

- A person would meet this on a busy machine, or with plugins that make OpenCode slow to start: the
  worker can't use `read_run` or `read_evidence` at the start of its first turn. The prompt still
  has the work item and the report of the stage before, and no permission depends on the server.
- ACP has no message that says whether a server is there. Lab knows it from its own side now: `lab
  mcp` notes that OpenCode listed its operations, and the runner waits for that before it sends the
  first prompt of a session, at most 15 s
  ([0031](../decisions/0031-operations-for-agents.md)).
- The test that found it stays as it is. What it asks for is what should happen.

## With the wait built

The same machine, at a load between 8 and 19, one run after the other:

| | Runs | First request with Lab's instructions | From `session.opened` to `prompt.sending` |
| --- | --- | --- | --- |
| Server 3 s late, OpenCode 6 s slower to start | 12 | yes, in all 12 | 3.6 to 3.7 s |
| No delay, before the change | 10 | yes | median 9 ms |
| No delay, with the change | 10 | yes | median 9 ms |

A normal start is no slower: from `engine.starting` to `prompt.sending` it took a median of 1.66 s
before and 1.56 s after. The note is there when `session/new` answers, so nothing is waited for.
After a wait, the runner gives OpenCode another 0.5 s to read what the server answered.

Not tested with the real OpenCode: another engine, a loaded session, a conversation, and how long a start of OpenCode takes
with real plugins. The logs of the 2 runs that started this are gone, so that they had the same
cause is likely, not shown.

## Repeat it

Put a program between Lab and `opencode acp` through the `engines` setting, have it run the server's
command after `sleep 3`, and put a plugin that waits 6 s into `plugins/` of the temporary OpenCode
configuration. Then search the fake model's requests for "You can only read".
