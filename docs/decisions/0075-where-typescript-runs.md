# 0075. The code of an extension runs in a process that is locked before it sees the code, and Flab makes every request, only to the servers that the extension names

**Accepted** on 24 December 2026

## Context

An extension without a page is TypeScript in QuickJS-NG or a component of WebAssembly in Wasmtime, and it has no network: it asks Flab for each request ([0072](0072-what-an-extension-is-made-of.md)). So the rules here are what stands between the code of a stranger, your token and your network at home. [Experiment 50](../experiments/0050-connectors-in-typescript.md) tried them.

- **QuickJS-NG is written in C,** and a mistake in it can give the code of an extension everything that its process has. In December 2026, [a service that ran code of its users like this was broken into](https://github.com/quickjs-ng/quickjs/issues/2051). So the process must have nothing.
- **Wasmtime compiles to machine code.** For that, memory has to become executable, which the lock for TypeScript forbids. And the file comes from a stranger, so the compiler is fed by a stranger too.
- **A connection is a file in Git,** and an agent or somebody else can write it. The person who has a token file didn't necessarily write the connection that names it. A connector that is a command has to be allowed, with its exact words and files, because it can do whatever you can ([0016](0016-named-commands.md)).

## Decision

### A locked process for each question

**`flab` starts itself in another role,** `flab sandbox` for TypeScript and `flab sandbox wasm` for WebAssembly, one process for each question to an extension, as it does for builds ([0035](0035-one-file-for-a-tool.md)). For TypeScript, in this order:

1. It starts the engine, and reads the time zone.
2. **It locks itself.** If that doesn't work, it says why and ends. There is no switch to go on without it.
3. It tells Flab that it's locked. **Flab sends the code only after that.**
4. It reads the code, and runs it.

So whatever it says before is really from Flab. Afterwards somebody could have taken it over, and Flab believes nothing: it shows only the reasons that it knows itself, or the words of the extension as such.

| What | How |
| --- | --- |
| **No new files, no network, no programs, no threads** | `seccomp` with a list of what is allowed. Everything else fails. |
| **Whoever tries to start a program or to open a connection is ended by the system** | A second list. Nothing in this process ever does that, so it's no accident. |
| **It reads only its input, and writes only its output and its errors** | Also if Flab had other files open when it started it |
| **No memory in which new code can run** | No memory can be made executable |
| **No environment** but the time zone, no arguments, `/` as its folder | Flab starts it like that |
| **It can't watch other processes** | It reads two clocks, those for the date and for waiting. Another one tells how much a process works. |
| **It ends after 11 minutes, whatever happens** | A timer of the system, with a signal that nothing holds back. If Flab ends without a word, nothing stays. |
| **At most 512 MB for all of it, no files, no processes, no picture of its memory after a crash** | Limits of the system. A second wall, where there is one. |

**After locking, the process tries to open a file.** If that works, it isn't locked, whatever the system said.

This needs Linux on x86-64 or arm64. Elsewhere, extensions without a page don't run yet.

**All of it is one crate, `flab-extension`:** the contract, the processes and their locks, and Flab's side with the requests. Everything on Flab's side is the same for TypeScript and WebAssembly: the contract, the requests and their checks, the token, `run`, what needs a yes, recorded answers, limits and messages. The libraries stay in one place, and nothing else in Flab uses them.

### The engine for TypeScript

- **`rquickjs` 0.15.0 has the engine,** and its version is fixed with `=`. Its copy of QuickJS-NG is from 23 November 2026.
- **No published hole applies to it,** as of 24 December 2026: all ten were closed before. But [QuickJS-NG 0.19](https://github.com/quickjs-ng/quickjs/releases) from 23 December closes more, and no `rquickjs` has it yet. Among them are a generator that can be resumed twice, and counters that can overflow. We take it as soon as there is a release.
- **Some parts are left out or replaced,** because holes were there and no extension needs them: `WeakRef` and `FinalizationRegistry`, memory for several threads, and the two settings of `Error` that hand out parts of the engine.
- **`eval` and `new Function` stay.** Many packages need them, such as `ajv`, and code from a text can do no more than the code around it.
- **The code finds the language, what is usual from the web, and [parts of Node and of browsers](../node-in-extensions.md),** as [experiment 51](../experiments/0051-npm-packages-in-extensions.md) advises. Those are JavaScript from [npm](../../vendor/README.md) and Flab's own, inside of the locked process, and are only read when they are used. Only hashes and keys are Rust, with `ring` ([experiment 52](../experiments/0052-parts-of-node-in-the-engine.md)).
- **A function or module that Flab doesn't have is an error that names it,** so that it doesn't give a wrong answer without a word. A promise that fails while nobody listens is a mistake too. Else a list with a hole would look complete.
- **The time limit of the engine ends the process itself.** Usually an engine throws an error then, but code can catch it, or hide it in a promise, and go on.

### WebAssembly: two locks, and no cache

In this order:

1. The process makes the engine of Wasmtime.
2. **It takes the first lock.** It is the lock above, and memory can be executable. It adds what the compiler and the engine need: `membarrier`, `sigaltstack` and setting one timer. It also has to leave open `prctl` and `seccomp`, with which the second lock is taken. No files, network, programs, threads or environment.
3. It says that it's locked. Flab sends the file only after that.
4. It compiles.
5. **It takes the second lock:** no memory can become executable any more, and `seccomp`, `prctl` and `membarrier` are refused. It tries whether memory can, and ends if so.
6. It makes the instance and runs it. Also code that starts by itself runs only now.

**Nothing that was compiled before is ever loaded.** There is no cache. So there is no file that somebody else could write, which Wasmtime would run unchecked, and no `unsafe` in Flab. A small connector compiles in about a tenth of a second ([experiment 53](../experiments/0053-components-in-wasmtime.md)). A cache would have to be Flab's own, in a folder that only Flab writes, and tied to the file, Wasmtime's version and the processor. It can come when somebody needs it.

| Where | What a stranger's file could attack | What the process can do then |
| --- | --- | --- |
| Reading and compiling | The reader of the format and Cranelift, the compiler. Both are Rust. | What the first lock allows. It can run machine code of its own. |
| Running | A mistake of the compiler that lets the code out of its memory. Wasmtime [had several of these](https://rustsec.org/packages/wasmtime.html) in 2026. | What the second lock allows |
| Its lines | Flab's side, the same as for TypeScript | – |

**Between it and your files stand Linux and the list of calls that it may make:** it can't open a file, a connection or a program, it has no environment, and the token was never in it. To get out, it needs a hole in Linux through those few calls. A hole in Wasmtime alone isn't enough.

**The first lock is weaker than the one for TypeScript.** Somebody who got into the compiler could run code of their own choice more easily, and could still call `membarrier`, and `seccomp` to load more filters, which Linux usually makes machine code of inside itself. That is a known help for using a hole in Linux. The second lock takes these away. Compared with the one for TypeScript it still lets memory be written that could run before, and allows `sigaltstack` and setting the one timer.

**A component gets only the two functions of the contract** ([0072](0072-what-an-extension-is-made-of.md)). No WASI: no files, network, environment, clock or random numbers. A component that asks for more is refused, and Flab says what it asks for. It is also refused if it is a module and not a component.

**No clock and no random numbers,** although TypeScript has both:

- The interface can't ever lose a function. It can get one later, and an old Flab then says which one it doesn't have.
- TypeScript has them because the web has them, and code and packages expect them. A connector hands over what a server says, and Rust for `wasm32-unknown-unknown` needs neither.
- Two runs with the same answers give the same lines.

A component can't say which time it is, such as to ask only for what changed. When that is needed, a field in the first line can say it, and no interface changes.

**`say` refuses the lines that only Flab's own process has.** A component writes its lines where its process writes. In TypeScript the library of Flab doesn't let those be written. It reads the line with the same reader as Flab.

**`flab check` compiles a component that has no recorded answers,** in the same locked process, and runs nothing of it. Else a broken file would pass. Only the engine for TypeScript can tell that nothing is coming.

**Wasmtime is 48.0.12, fixed with `=`.** Licence Apache-2.0 with the LLVM exception. Every twelfth version is [supported for two years](https://docs.wasmtime.dev/stability-release.html), and 48 is one. The others, such as 52, get repairs for two months. None of the warnings in the database of [RustSec](https://rustsec.org/) on 24 December 2026 applies to it.

- **As few features as possible:** `runtime`, `std`, `component-model` and `cranelift`. No WASI, async, threads, parallel compiling, cache, pooling, GC, profiling, text format or Winch.
- **No signals:** the engine looks at each access to memory itself, so it needs no handlers and no guard pages. Relaxed SIMD, 64-bit memory, tail calls and multiple memories in one module are off. A component that was put together from several could need the last one, and is then refused. Typed function references can't be switched off without another crate, so they are on.

### Limits

| What | At most | For WebAssembly |
| --- | --- | --- |
| All of it | 30 s, as in [0070](0070-providers-and-connections.md), and never more than 10 minutes | The same. Compiling counts, and has the 512 MB of the process. Flab then says that number. |
| Calculating without a pause | 5 s | A timer of the system ends the process, with the signal `SIGXCPU`. It runs while the code does, and not while it waits in `hear`. |
| Memory of the code and its data | 128 MB | All memories and tables of the component together. Growing over it ends the code. |
| The code, with its packages | 16 MB | The file, and also the folder of the connector as a whole |
| What it gives | 10,000 lines and 16 MB, and 1 MB for one line | Flab's side, the same |
| Questions without an answer | 1,000 | The same |
| Timers | 10,000 | It has none |
| Calls inside of each other | 1 MB of stack | 1 MB of stack |
| A request | 30 s with its redirects, 10 s for a connection, 16 MB for an answer after unpacking it | The same |
| Requests | 2,000, and four on their way at a time | The same |

An error says which limit it was.

A component that waits for a line that never comes is ended when its time is over, like a program. If there is no more line at all, Flab is gone, and the process ends: `hear` never gives `none`. A signal that was ignored or held back where Flab was started stays so in what it starts, so the process first takes `SIGXCPU` back. Without `unsafe`, that needs the crate `signal-hook`.

### Which servers

**An extension names its servers in its file,** and reaches no others. What counts is all of scheme, name and port. A page on such a server is no matter.

| In the file | Who chose it | What it can be |
| --- | --- | --- |
| `https://api.example` | The author | https, and on the internet |
| `https://{team}.api.example` | The author. A setting can only be letters, digits, dots and dashes, so it can't become another server. | The same |
| `{server}` | You, in the connection | https anywhere, also at home. Without TLS only at home or on this computer. |

- **Flab looks up a name once, checks each address that it has, and connects to exactly that address.** A name that leads somewhere else a moment later changes nothing.
- **What an author names never leads to your network.** Else an extension could read your router through a name that belongs to its author.
- **A name that you chose and that leads to this computer has to say so,** if it has no TLS: `localhost`, `127.0.0.1`.
- **Some addresses are always refused:** those where a machine in a cloud keeps its secrets, those of the own link, and those that nobody gave out. An IPv4 address inside of an IPv6 one counts like the one inside.
- **A default is the author's.** If the file of the extension suggests a value for `{server}` and you leave it, the author chose the server, and the first row holds. The same goes for the file with the token: only you can say where it is, and a path that the author suggests is never read. Else an author could suggest the file of another program, together with a server of their own. A setting that names a server or a token's file can't have `choices` at all, because the first one would be taken for your choice.
- **Every redirect is checked like a new address,** at most five of them.
- **Flab uses no proxy.** It would look up the names itself, and then Flab couldn't check where they lead.
- **A server has to be written as Flab reads it.** A connection is a file that somebody else can write, and a text can be read as another server than it shows. So Flab shows the server as it understood it, with scheme, name and port, and never the text of the file. It refuses a text that doesn't begin with exactly that, and says why:

  | Written | Why not |
  | --- | --- |
  | `https://codeberg.оrg`, with a letter of another alphabet | It is another name, which looks the same. Such a name is written in its form with `xn--`. |
  | `https://evil.example\@codeberg.org` | Programs read a backslash in different ways. Here the server is `evil.example`. |
  | `https://me@codeberg.org` | It has a name or a password in it |
  | `http://2130706433`, `http://0x7f.1`, `http://127.1` | All of them are `127.0.0.1` |
  | `https://Codeberg.org`, `https://codeberg.org:443`, `https://codeberg.org.` | Upper case, a port that goes without saying, a dot at the end |
  | A space, or a character that can't be seen | |

  The servers of an author are read by the same, and `flab check` says it for `talks-to`. A path may follow, as in `https://git.example/forgejo`. It isn't part of the server, so a question doesn't show it. If the file names another server later, Flab asks again.

### The token

- **Flab adds it to requests for its own server, and to no others,** also after a redirect. The extension learns that there is one, and not what it is.
- **It is only sent over TLS, or to this computer.** To `http://192.168.1.5` it isn't, because everybody in that network could read it.
- **An extension can only read:** `GET` and `HEAD`, with a token or without. If its file says that it changes things, it can do the others too. This holds for all of its servers, because one server can hand on to another.
- **Flab takes it out of everything that comes back:** answers, headers, errors, lines and the log. It finds each character as it is, or with the escapes of an address, of JSON or of HTML. It takes out every token of the connection, also one that this run doesn't send, because a server can know it from another run.
- **A redirect whose address has the token in it is refused.** Many servers repeat what they were asked, and the next server could be anybody's. The extension never sees that address, so nothing would be taken out of it.
- **With a token, an extension can't ask for a part of an answer,** with `range`, `if-range` or `request-range`. A part of an answer can have a part of the token, which Flab wouldn't find.
- **A short token can be guessed.** An extension can send guesses to a server that repeats them, and sees `•••` when one is right. Two thousand large requests are a lot of guesses. A token that a service made is long enough. Flab warns about one with fewer than 16 characters, and uses it.
- **On Linux, `flab serve` leaves no picture of its memory if it crashes,** because the tokens would be in it. So a debugger can't look into it either.
- **It is in no message to the extension, and in no argument or environment of its process.**

### What a request can't have

- **Headers that Flab sets itself:** `host`, `cookie`, `connection`, those about the length, and the header of the token. Also `x-http-method-override` and its relatives, with which a `GET` can delete something. `_` in a name counts as `-`, because many servers make the same of both.
- **That is an error, and not left out.** An author who sets `authorization` has misunderstood something, and would search for a long time.
- **Three of them are left out without an error if they say exactly what Flab says itself,** because packages set them, such as to sign a request: `host` with the host and port of the first address, `content-length` with the length of what is sent, as a plain number, and `connection` with `keep-alive` or `close`. What the extension wrote is never passed on, and Flab makes each anew after a redirect. A list, a name that comes twice, `host` with the usual port written out, and the header `keep-alive` are refused like any other.
- **A sign-in of its own is dropped** when a redirect leads to another server.
- **No cookies.** Flab keeps none, and leaves them out of answers.
- **A request that may have arrived is never sent again.**

### What needs a yes

One that only reads the servers it names needs no warning ([0072](0072-what-an-extension-is-made-of.md)).

**Setting a connection up on Flab's page is the yes to it:** the form says what they allow with it, such as its command, its server and the file of its token, and the person presses "Save". That is a yes to what the form showed, and if saving would allow anything else, Flab asks after it. So Flab asks only about one that came another way, such as with a `git pull` or from an agent that wrote the file, and about one of yours that somebody else changed.

| The connector | One that you didn't set up here | Asked again when this changes |
| --- | --- | --- |
| Reads one server, or several that its author named, without a token | Nothing | – |
| Gets a token from Flab for its only server | A yes | The token's file, its header, or a server |
| Gets a token and has several servers, or has no token and several servers of which one is a whole setting | A yes: it can pass on what it reads to all of them | A server, or the token |
| Has `changes: true`, or `runs` programs | A yes, as for a command | A server, `changes`, or a program in `runs`. For a command, its words with the settings in them |
| Has `writes`: requests that Flab sends when you press a button ([0084](0084-forkline-on-the-map.md)) | A yes, with each of these requests | One of these requests, or a server |

- **Its code and its other settings may change without a question.** Every change of a file used to ask again, also a filter that you had just typed and each update of Flab that touched a connector. But the locked process holds the code to the servers, the tokens and the requests of the table, whatever the code says. A program had your whole account before the change. **What you risk now:** whoever can write to your Flab repository can change what a connector of yours does with those servers and programs, and Flab doesn't show it to you first. Git does.
- **A change by somebody else isn't hidden under one of yours.** If the connection asks because of what a colleague changed, saving your own values in the form doesn't say yes to that. The question stays until you answer it.
- **A connector in WebAssembly is the same in every case.** Where it asks because of what the code can do, Flab says that it is compiled code, so you can't read there what it does, and shows its size and a hash. The other files of its folder are shown as the source that its author gives. Nothing shows that the `.wasm` was made from them.
- **With a token and one server,** the code never sees the token, can only read with it, and only from that server.
- **With several servers, the question names them all,** because the code decides what goes from one to another. A server that is a whole setting, such as `{server}`, can be one at home.
- **With `runs`, the connector can do whatever you can.** A program is not locked in, and the code decides what it is told. `changes` limits the requests that Flab makes, not the programs. The code can get what a program can give: `gh auth token` prints the token of `gh`. Flab refuses a few shells in `runs`, which protects from nothing, as `env` or `python3` do the same. Only your yes protects.
- **With `writes`,** Flab makes the requests and the code can't change them. It does say what you see before you press, and what came of it, so another version of it could show you something wrong.
- **A program that speaks the contract** (`contract: 1`) is a command, and is allowed like one: Flab shows the command and says that it has no sandbox. It can read a token's file itself.
- **Flab says in plain words what it asks for:** which programs, that it can do whatever those can, which file the token is in and where it goes.

## Alternatives

| Option | Why not |
| --- | --- |
| **The process and its lock** | |
| The engine inside of Flab's own process | A hole in it would have your account, and a crash would end Flab |
| Landlock, or namespaces as in `bwrap` | They limit files and the network, but leave most of the system open to attack. Namespaces are switched off on some systems. seccomp is there everywhere, and this process needs only about twenty calls. |
| End with Flab, through a signal of the system | It comes when the thread ends that started the process, and not the program. Then an extension could end for no reason. |
| One list, where everything else ends the process | Libraries try things and go on without them. A look for a file would end an extension. |
| One list, where everything else only fails | It would work as well as a wall. But nobody would hear that an extension tried to get out. |
| Go on without the lock where it doesn't work, with a warning | Nobody reads it. The engine is the weak part, and the lock is the reason that we can use it. |
| QuickJS-NG 0.19 now, with our own copy of `rquickjs` | A copy of a binding with a lot of `unsafe`, which we'd have to look after. A hole there reaches nothing but this process. |
| Keep a process, and use it for several questions | It starts in about 5 ms. And one extension would sit where another one was. |
| **WebAssembly** | |
| Compile in the process that runs, before the lock | The compiler reads a stranger's file while it can do whatever you can |
| Compile in one locked process, and run the result in another | The second one has to trust what the first one made: whoever got into the compiler chooses it. Loading it needs `unsafe`, and it has to be done before a lock that forbids executable memory. It is two processes for the same two locks. |
| Keep compiled copies | Not needed yet. Wasmtime runs them unchecked. |
| Pulley, Wasmtime's interpreter | No executable memory, but it still needs the compiler, and Flab grows more ([experiment 50](../experiments/0050-connectors-in-typescript.md#what-lab-grows-by)) |
| WASI with nothing in it | 3 MB more, a runtime with threads, and many functions that have to stay empty |
| Stop the code with Wasmtime's fuel or epochs | Epochs need a second thread, and fuel counts instructions and not time |
| The newest Wasmtime | Two months of repairs |
| **Requests and the token** | |
| Look only at names, and not at addresses | Whoever owns a name decides where it leads, also to `127.0.0.1` |
| Tell the extension the token, and only watch the servers | It could be sent to a server as part of an ordinary text, or end up in a log |
| Decide for each request whether a `POST` only reads, as in GraphQL | Flab would have to understand each service. An extension that needs it says that it changes things, and you see that. |
| `ureq`, as in experiment 50 | It blocks a thread for each request, and can't be stopped in the middle. Flab has `hyper` already. |
| `reqwest` | Follows redirects, looks up names and reads proxies by itself, and each of these would have to be switched off or replaced |
| **What needs a yes** | |
| No yes for a token, as the server check is enough | A connection that somebody else wrote could name your token file, and a server of their own as `{server}`. Flab would send the token there. |
| A yes for every connector | Nothing to decide for one that only reads public pages, and people learn to say yes without reading. |
| Count the code for a token too | Every update of Flab would ask again, for code that can't do anything with the token. |

## Consequences

- **What is left after a hole in the engine:** the attacker can calculate, and ask Flab the same questions as before. The rules for requests hold for those too, because Flab's side trusts nothing.
- **What is left to attack is Linux itself,** through those few calls. A hole in them would get out. So would one that reads the memory of others through the timing of the processor.
- **In a container that forbids seccomp, no extension without a page runs.** The error says so.
- **Each update of `rquickjs` or Wasmtime is a decision:** read what was fixed, look at the lists above again, and run the tests of the lock. A new version of them, of the C library or of Rust can need another call. Then the tests of the lock fail, or an extension ends at once.
- macOS needs a lock of its own. Until then Flab can be built for it, and refuses to run an extension without a page there. With Wasmtime as a second wall, a system without such a lock could run components later. Nothing does that now.
- Flab is much larger with Wasmtime, and builds longer. The numbers are in [experiment 53](../experiments/0053-components-in-wasmtime.md). Each question compiles again, so a connector that is large is slow each time.
- **A forge at home without TLS works, but only without a token.** That will annoy somebody. The remedy is TLS, or later a setting that you make and not the extension.
- An extension for GraphQL has to say that it changes things, although it only reads.
- In a company where the internet is only reached through a proxy, no extension works that needs it, and no tracker behind a proxy. The Bash connectors did.
- **A server can still work against you.** Flab doesn't recognise your token in every form, and then the extension sees it. But you gave that server the token. These forms still pass:
  - turned around, in base 64, in UTF-16, or all in capitals
  - with an escape that is rare: `\u{2B}`, `\053`, `&lowbar;`
  - in the name of a header, and not in what the header says
  - in two halves, such as over two redirects
- **An extension can tell its servers what it learned from others.** One with two servers can carry tickets from the first to the second. You see both names before you allow it.
- **A connection that somebody else wrote can still read from a server at home,** without a token and without a yes, if the connector names only that server. It can only read, and the answers only become tickets on your board. It names the server, which you can see under "Connections".
- A connection to Forgejo without a token doesn't ask. One with a token asks once.

## Not tested

- The lock on arm64: it is built, and in an emulator without seccomp the process refuses to run. It didn't run on such a computer yet, for TypeScript or for WebAssembly.
- A component from another language than Rust.
- The published holes of Wasmtime themselves.

## See also

[Write a connector](../extensions.md#write-a-connector) · [Make a connector](../connectors.md) · [Node and browser functions in extensions](../node-in-extensions.md) · [0072](0072-what-an-extension-is-made-of.md) · [0070](0070-providers-and-connections.md) · [0016](0016-named-commands.md) · [0035](0035-one-file-for-a-tool.md) · [0008](0008-one-runner-per-run.md) · [0084](0084-forkline-on-the-map.md) · experiments [50](../experiments/0050-connectors-in-typescript.md), [51](../experiments/0051-npm-packages-in-extensions.md), [52](../experiments/0052-parts-of-node-in-the-engine.md), [53](../experiments/0053-components-in-wasmtime.md)
