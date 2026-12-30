# 102. What holds up installing the browser on GitHub's runners?

30 December 2026 · `ubuntu-24.04`, Playwright 1.66.1

## Question

Twice on one day, a part of the page's tests stayed in `playwright install --with-deps webkit` for 25 minutes or more, while other parts needed under a minute. Was it the packages of the system or the download of the browser?

## Setup

The logs and times of the jobs of two runs of "Check".

## Result

**It was the packages, from the runner's mirror, `azure.archive.ubuntu.com`.** It didn't stop, it crawled. In one job the 221 MB of packages took 39 minutes, at 93 kB/s, and the tests then had no time left. The other was cancelled while it got them, after its lists had come at 82 kB/s. In the same runs, the whole step of other parts took 19 to 52 seconds, and one more got them at 314 kB/s, in 12 minutes. The window's job, which installs other packages from there, once took 22 minutes for its step.

**The browser wasn't it:** WebKit came from Playwright's server in 4 seconds.

apt has no least speed: its time limit is for a server that sends nothing. It takes a second mirror from its list only when the first fails.

## What follows

[`fetch-packages.sh`](../../.github/fetch-packages.sh) downloads the packages before they are installed, with a limit of 2 minutes for the lists and 5 for the packages. After a try that fails, it takes the runner's own mirror out of the list, so apt goes to Ubuntu's, and the next try goes on from what is there. After three the job fails. Only `apt-get` is ended, and only while it downloads.

**Not tried:** on a runner. The script was tried with stand-ins for `sudo` and Playwright, which showed nothing of apt itself. How fast Ubuntu's servers are when the mirror crawls isn't known. The release workflow installs packages too, and has no limit.

## Repeat it

```sh
gh api --allow-escape-sequences repos/forkline/flab/actions/jobs/<id>/logs | grep -E 'Fetched |Need to get'
```
