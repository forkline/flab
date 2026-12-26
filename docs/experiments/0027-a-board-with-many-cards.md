# 27. How fast is a board with many cards?

24 December 2026 · Linux 6.18, Ryzen 9 5950X, Chromium 161 headless · Belongs to [0070](../decisions/0070-providers-and-connections.md#a-board-is-a-block-and-the-tickets-tool-an-example)

## Question

A board draws at most 100 cards in a column and counts the rest. Is that enough for 500 tickets, and for 5,000 rows?

## Setup

`pnpm bench:blocks` shows a board of five columns inside an isolated tool, in a window with room for all of them. Each step is done ten times. Other programs used the same computer meanwhile.

**The limits** were written down before anything was measured. The times are from the data to the picture, as a median of ten.

| What | 500 cards | 5,000 cards |
| --- | --- | --- |
| Open the board | 100 ms | 150 ms |
| New data in which 20 cards moved to another column | 50 ms | 100 ms |
| New data in which nothing changed | 50 ms | 100 ms |
| An arrow key, until the next card has the focus | 32 ms | 32 ms |

If a limit is missed, fewer cards are drawn in a column.

## Result

| What | 500 cards | 5,000 cards |
| --- | --- | --- |
| Open the board | 17 ms (longest 27) | 20 ms (longest 37) |
| New data in which 20 cards moved to another column | 17 ms (longest 17) | 17 ms (longest 20) |
| New data in which nothing changed | 17 ms (longest 17) | 17 ms (longest 28) |
| An arrow key, until the next card has the focus | 17 ms (longest 17) | 17 ms (longest 17) |
| Cards that are really in the page | 500 | 500 |

One picture takes 16.7 ms, so 17 ms means that the work was done before the next one. All limits are met.

## What follows

- 100 cards in a column stay the limit. More of them would be fast enough too, but nobody reads that many.
- The number of columns has no limit. We didn't measure a board with a hundred of them.

**Not tested:** a phone, and a slower computer.

## Repeat it

`pnpm bench:blocks` in `ui/`.
