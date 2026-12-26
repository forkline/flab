# 15. Which library can read a date out of a sentence?

23 December 2026 · Rust 1.100 · interim 0.2.3, parse_datetime 0.18.0, date_time_parser 0.2.0 · Led to [0032](../decisions/0032-work-items-in-files.md)

## Question

"Fix the rounding tomorrow at 10" should give a text and a date. Lab must never guess silently: if the words aren't clear, there is no date. Does a library do that, or do we write a small parser?

## Setup

- We looked for Rust libraries that read English dates, and looked up their licence, last release and use on crates.io. All of these have the MIT licence.
- 27 lines went through three of them, on Wednesday 23 December 2026 at 9:00 in Madrid.
- interim and parse_datetime read a whole text as a date and don't search in a sentence. So we gave them the end of each line, the longest end first, and took the first one they accepted.

| Library | Last release | Why we looked at it |
| --- | --- | --- |
| interim | November 2026 | The maintained successor of chrono-english, works with our time library |
| parse_datetime | November 2026 | Used by the Rust version of `date` |
| date_time_parser | August 2022 | Searches in a sentence |

We didn't run human-date-parser, fuzzydate and two_timer. They also read a whole text, and work with another time library.

## Result

| Line | interim | parse_datetime | date_time_parser |
| --- | --- | --- | --- |
| Fix the rounding tomorrow at 10 | **1 January of the year 10** | **today**, 10:00 | tomorrow, 10:00 |
| tomorrow at 3 | **the year 3** | **today**, 3:00 | tomorrow, **15:00** |
| 24 December at 10:30 | right | **today**, 10:30 | nothing |
| next Friday | 1 January | 25 December | 1 January |
| Wednesday, on a Wednesday | in a week | today | nothing |
| 5/6 | 5 June | 6 May | 6 May |
| 2026-03-29 02:30, which doesn't exist in Madrid | **3:30**, without saying so | **today**, 2:30 | no day, **20:26** |
| Fix error 500 | **the year 500** | **today**, 5:00 | **17:00** |
| Read chapter 3 | **the year 3** | **today**, 3:00 | **15:00** |
| Rename the button to Tomorrow | **tomorrow** | **tomorrow** | **tomorrow** |
| Make the build finish in 10 minutes | **in 10 minutes** | **in 10 minutes** | **in 10 minutes** |

- They are made for text that is known to be a date. There, a guess is fine. In a sentence, almost any number becomes one.
- They don't agree about "next Friday", "Wednesday" and "5/6". People don't either.
- None of them says why something isn't clear, or that it changed a time because the clocks change.
- Some return a time even if only a day was said, so the two can't be told apart.

## What follows

Lab has a parser of its own, of about 500 lines without the tests and without a new dependency. The time library does the calendar, the time zones and the summer time.

- It looks **only at the end** of the first line, or at the start with a comma or a colon after it.
- It knows today, tomorrow, weekdays, "24 December", "2026-12-24" and "in 3 days", with a time such as "at 10", "10:30", "4 pm" or "noon".
- **It says why there is no date** if the words can mean two things: "at 3", "next Friday", "Wednesday" on a Wednesday, "on 5/6", "tomorrow morning", a time that has passed, or one that the change of the clocks skips or repeats.
- It doesn't take a date that is tied to the work: "the report **for** Monday", "fix **what** broke on Monday", "make it finish **in 10 minutes**".
- "At 7" to "at 12" count as the morning and noon, because that is when people plan things. The result is shown, so it isn't silent.

**What it gets wrong:** it can't understand a sentence. "Fix the build Kim broke on Monday" gets next Monday, and "Check that the deploy works tomorrow" gets no date. That's why the person always sees what was understood, before or right after it is saved.

**Not tested:** real sentences from daily work. The lists in the tests are ours. Other languages aren't supported.

## Repeat it

The program was a one-off script. The lines that Lab reads, and those it refuses, are in the tests of `crates/lab-core/src/sentence.rs`.
