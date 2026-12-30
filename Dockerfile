# The two images of Growth OS: `program`, for the api and the worker, and `web`, the page and the front
# door. deploy/compose.yml runs them. Every image is pinned by digest.

# node:22.24.0-trixie-slim
FROM node@sha256:45721e27b64d8e502e2f73c1662ecc4ec1e21da6c750402cbff7b508b4e42298 AS page
ENV COREPACK_ENABLE_DOWNLOAD_PROMPT=0
WORKDIR /work/frontend
RUN corepack enable
COPY frontend/package.json frontend/pnpm-lock.yaml frontend/pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile
# The type check of the build reads the tests too, and they read the example data. The page itself
# holds none of it, see scripts/check-page.sh.
COPY seed ../seed
COPY frontend ./
RUN pnpm build

# rust:1.100.1-slim-trixie, the version of rust-toolchain.toml
FROM rust@sha256:ad7ede69a91f2774ba938f9beeb7971568f056854f269b7be7b27cfb4d72062e AS build
WORKDIR /work
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY migrations migrations
COPY src src
RUN cargo build --release --locked

# gcr.io/distroless/cc-debian13:nonroot. It has no shell and no other programs.
FROM gcr.io/distroless/cc-debian13@sha256:147226966a55b5d45e282d5c504872f2b0abcc2ef2a3a7eba44f8e175f872bdd AS program
COPY --from=build /work/target/release/growthos /growthos
USER nonroot
ENTRYPOINT ["/growthos"]

# nginx:1.30.9-alpine
FROM nginx@sha256:83cc137be6094da4a311e2882a048eb15d463ff06250f4c05dd611d27468bdce AS web
COPY deploy/nginx.conf deploy/headers.conf deploy/place.conf /etc/nginx/
COPY deploy/app.conf.template deploy/certificate.conf.template deploy/door.stream.template \
  /etc/nginx/templates/
# After 20, which writes the file that it changes.
COPY deploy/without-ipv6.sh /docker-entrypoint.d/25-without-ipv6.sh
COPY --from=page /work/frontend/dist /page
