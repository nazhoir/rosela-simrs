# SPDX-License-Identifier: AGPL-3.0-or-later
# The update agent: rosela-updater with the Docker command line and Compose.
# Build from the repository root:
#   docker build -f infra/docker/updater.Dockerfile -t rosela-updater .
FROM rust:1-alpine AS build
RUN apk add --no-cache musl-dev
WORKDIR /src
# Stamped by the release workflow; empty in a build from source.
ARG ROSELA_RELEASE_VERSION=
ARG ROSELA_UPDATE_PUBLIC_KEY=
ARG ROSELA_UPDATE_FEED=
ENV ROSELA_RELEASE_VERSION=$ROSELA_RELEASE_VERSION \
    ROSELA_UPDATE_PUBLIC_KEY=$ROSELA_UPDATE_PUBLIC_KEY \
    ROSELA_UPDATE_FEED=$ROSELA_UPDATE_FEED
COPY . .
RUN cargo build --locked --release -p rosela-updater

FROM docker:29-cli
COPY --from=build /src/target/release/rosela-updater /usr/local/bin/rosela-updater
ENTRYPOINT ["/usr/local/bin/rosela-updater"]
CMD ["serve", "--kind=compose", "--socket-group=65532"]
