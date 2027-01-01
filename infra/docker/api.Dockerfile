# SPDX-License-Identifier: AGPL-3.0-or-later
# API, worker and roselactl in one image. Build from the repository root:
#   docker build -f infra/docker/api.Dockerfile -t rosela-api .
FROM rust:1-bookworm AS build
WORKDIR /src
# Queries are checked against the committed .sqlx/ data; no database needed.
ENV SQLX_OFFLINE=true
# Stamped by the release workflow; empty in a build from source.
ARG ROSELA_RELEASE_VERSION=
ARG ROSELA_UPDATE_PUBLIC_KEY=
ARG ROSELA_UPDATE_FEED=
ENV ROSELA_RELEASE_VERSION=$ROSELA_RELEASE_VERSION \
    ROSELA_UPDATE_PUBLIC_KEY=$ROSELA_UPDATE_PUBLIC_KEY \
    ROSELA_UPDATE_FEED=$ROSELA_UPDATE_FEED
COPY . .
RUN cargo build --locked --release -p rosela-api -p rosela-cli

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /src/target/release/rosela-api /usr/local/bin/rosela-api
COPY --from=build /src/target/release/roselactl /usr/local/bin/roselactl
USER nonroot
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/rosela-api"]
CMD ["serve"]
