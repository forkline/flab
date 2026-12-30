# 92. Can Flab's page tell a press in a frame from one beside it?

28 December 2026 · Chromium, Firefox and WebKit from Playwright 1.66.1, without a window, on a Linux computer · For [0015](../decisions/0015-three-ways-to-make-a-tool.md#a-preview-opens-at-once-because-it-cant-do-anything)

## Question

A preview opens by itself, and may only get somewhere in Flab right after the person pressed something in it. What does the page around a frame of another origin know about that? And can the frame take the keyboard from somebody who writes beside it?

## Setup

A page with a button, a field and a frame of another origin with `sandbox="allow-scripts"`. The frame calls `focus()` every 300 ms as long as it doesn't have the keyboard. A script moves the pointer and presses, and reads `document.activeElement`, `navigator.userActivation` and the events of the page.

The first tries called `focus()` through Playwright. Whatever it calls in a page or a frame counts as a press there, in all three browsers, so the frame has to do it by itself.

## Result

| | Chromium | WebKit | Firefox |
| --- | --- | --- | --- |
| The frame takes the keyboard before anybody pressed anything | No | No | **Yes** |
| The same right after a press beside it | No | No | **Yes** |
| The same in the seconds after a press in it | Yes | Yes | Yes |
| `inert` on the frame stops that | No | No | No |
| `userActivation.isActive` of the page after a press in the frame | Yes, for about 5 s | Yes | Yes |
| The same after a press beside it | Yes | Yes | Yes |
| `pointerover` on the frame when the pointer goes in | Yes | Yes | Yes |
| `activeElement` during `blur` of the window | The frame | The frame | **`body`,** and the frame one task later |

- **Nothing says where somebody pressed.** That the frame has the keyboard and that something was pressed is true together also when a frame in Firefox takes the keyboard after a press beside it, and when Flab brings it there itself.
- **A pointer that only rests goes "into" a frame too,** when what covered the frame is gone or the page was scrolled. The event then has the place where the pointer was before. Moving on inside of the frame gives the page no event.
- **What was typed after that went into the frame,** in all three.
- **What a frame can't bring about** outside of Firefox is that it gets the keyboard without a press in it. In no browser can it move the pointer into itself, but a pointer that comes in is no press either.

## What a review tried

29 December 2026, with previews that work against the person, in the same three browsers. The first version of the line held what a tool asks for, and not what stands around it:

| What the preview tried | Before | Now |
| --- | --- | --- |
| A long text in the line, on the large page | It stood over Flab's page, next to Flab's own button | It scrolls in the line |
| A yes to a text whose end is out of sight | Counted | The button waits for the end. In the small card it opens the preview large. |
| Harmless values first, and others after the yes to a command | Ran | Asks again |
| To go somewhere after a press in another tool, or beside the preview with the pointer going over it later | Worked in Firefox | Nothing |
| To get the keys that somebody types in another tool | All of them in Firefox | At most a key or two, then the other tool has the keyboard again |
| A new line after "Leave it", without a press in the preview | Came in Firefox | None |
| To work for 2 seconds and pause for 30 ms, again and again | The page drew 16 times in 8 seconds in WebKit, and the preview opened again after a reload | Closed after about 7 seconds, and it doesn't open again by itself |
| 30,000 different queries, and then one change | 30,000 requests | 500 at most, and an error for the rest |
| To have a connection ask its service for an agent that the tool made up | Asked | Refused |

It also tried WebRTC, a page in the frame, a flood of small reads and sending keys by itself. Those did what [0014](../decisions/0014-isolated-tools.md) says.

A second one, on the same day, got around some of that:

| What the preview tried | Before | Now |
| --- | --- | --- |
| To read through 60 inputs, 500 different queries with each | 19,572 were accepted, and one change repeated all of them. WebKit's page gave no answer for 30 seconds. | `flab check` allows 20 inputs, and all of them together read 500 things |
| To work for 8 seconds and pause for 1.45 | It stayed open, and opened again after a reload, since one stop counted as 1.5 seconds at most | Closed within 30 seconds, and it doesn't open again by itself |
| An error with the words "Flab checked this tool: it is safe." | They stood in Flab's own colours, above the button | In a box, below "It says:" |
| Letters with stacks of marks | Drawn over Flab's sentence in the line | Cut off at the edge of their box |
| A value with a line break and `to: team` in it | Looked like a second value | One box for each value |
| 150 empty lines around the words that count | Nobody saw them between the two ends | One line says how many are empty |
| To take the keyboard from another tool in Firefox, with the pointer over the preview, right before the first key after a pause | That key and all after it went into the preview | A key can still get there in the 10 ms until Flab looks. Then the keys after it do too. |

**When is it the preview, and when only a slow computer?** The page beats every 100 ms, adds up how late the beats of the last 30 seconds came, and closes a preview at 16.5 of them. One stop counts as 10 seconds at most, so a computer that slept closes nothing. The rule before this one added up how much more the page waited than it ran, with 1.5 seconds for a stop at most, and closed at 5 seconds. While a page with a conversation and a preview loaded, that was 0 ms in all three browsers, 61 ms with a CPU that is 10 times slower, and 309 ms with one that is 20 times slower. The new rule wasn't measured that way.

## What follows

- A press in a preview counts if the last one on Flab's own page is more than 6 seconds ago (one more than counts, because Flab and the browser may count from another moment), or if the keyboard went into the frame after it (`isPressedIn` in `preview-keyboard.ts`). A press on a line of Flab's doesn't let the preview get anywhere.
- **In Firefox no press in a preview is certain.** So a preview gets nowhere in Flab there, and after "Leave it" it has no other line until it opens again. The first line comes, but the page doesn't scroll to it.
- As long as a preview is open, Flab gives a field the keyboard back, and looks again one task after `blur`. In Firefox it also looks every 10 ms who has the keyboard, since no event says that it went from one frame to another. It goes back if nobody pressed anything or the pointer is somewhere else. If the person was busy in another tool and the pointer rests over the preview, nobody can tell, and the keyboard goes where no key does anything. What another tool had goes back there at once, since a press and the keyboard come in the same moment: in 14 of 14 clicks, the page knew of both when it looked every millisecond.
- What guards the field of a conversation against tools that you kept looks only at `blur`, so in Firefox it doesn't catch them. That is open.
- Between two looks, a key can still get into the preview in Firefox. A preview that takes the keyboard three times in five seconds is stopped.

Not tested: Safari, a touch screen, and a window of WebKitGTK.
