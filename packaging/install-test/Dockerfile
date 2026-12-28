# A clean system with Node, Git and certificates, as somebody has who installs Flab.
ARG BASE
ARG NODE
ARG BUN=oven/bun:slim
FROM ${NODE} AS node
FROM ${BUN} AS bun
FROM ${BASE} AS system
# Node with npm. Not all of `/usr/local`, in which Fedora has links where others have folders.
COPY --from=node /usr/local/bin/ /usr/local/bin/
COPY --from=node /usr/local/lib/node_modules/ /usr/local/lib/node_modules/
RUN if command -v apk >/dev/null; then apk add --no-cache git openssl ca-certificates; \
    elif command -v apt-get >/dev/null; then apt-get update -qq && \
      apt-get install -qq -y --no-install-recommends git openssl ca-certificates libatomic1 >/dev/null; \
    else dnf install -q -y git-core openssl ca-certificates libatomic /usr/bin/script; fi

FROM system AS npm

FROM system AS pnpm
RUN npm install --global pnpm@12

# Only the program of Bun. Node stays, which runs the launcher as for most who use Bun.
FROM system AS with-bun
COPY --from=bun /usr/local/bin/bun /usr/local/bin/bun

# With what Flab's window needs, and a screen that nobody sees. Its tester isn't root, as a person who
# uses Flab isn't. Last, so that a builder that takes every stage before the asked one doesn't pay for it.
FROM system AS window
RUN if command -v apt-get >/dev/null; then \
      apt-get install -qq -y --no-install-recommends libwebkit2gtk-4.1-0 xvfb x11-utils >/dev/null; \
    else dnf install -q -y webkit2gtk4.1 xorg-x11-server-Xvfb xwininfo; fi && \
    { id 1000 >/dev/null 2>&1 || useradd --create-home --uid 1000 tester; }
USER 1000
