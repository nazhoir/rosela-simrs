# SPDX-License-Identifier: AGPL-3.0-or-later
# SvelteKit web app on Bun (adapter-node). Build from the repository root:
#   docker build -f infra/docker/web.Dockerfile -t rosela-web .
FROM oven/bun:1 AS build
WORKDIR /src
COPY . .
# Stamped by the release workflow; empty in a build from source.
ARG ROSELA_RELEASE_VERSION=
ENV VITE_ROSELA_VERSION=$ROSELA_RELEASE_VERSION
RUN bun install --frozen-lockfile --filter '@rosela/web' \
 && bun run --cwd apps/web build

FROM oven/bun:1-slim
WORKDIR /app
COPY --from=build /src/apps/web/build ./build
ENV NODE_ENV=production HOST=0.0.0.0 PORT=3000
USER bun
EXPOSE 3000
CMD ["bun", "build/index.js"]
