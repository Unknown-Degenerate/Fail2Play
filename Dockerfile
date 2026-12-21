FROM debian:bookworm-slim AS angband-builder
RUN apt-get update && apt-get install -y --no-install-recommends build-essential autoconf automake libtool pkg-config git ca-certificates libncurses-dev ncurses-base locales && rm -rf /var/lib/apt/lists/*
COPY scripts/build-angband.sh /usr/local/bin/build-angband
RUN /usr/local/bin/build-angband /opt/fail2play/angband

FROM debian:bookworm-slim AS brogue-builder
RUN apt-get update && apt-get install -y --no-install-recommends build-essential git ca-certificates libncurses-dev ncurses-base && rm -rf /var/lib/apt/lists/*
COPY scripts/build-brogue-ce.sh /usr/local/bin/build-brogue-ce
RUN /usr/local/bin/build-brogue-ce /opt/fail2play/brogue-ce

FROM debian:bookworm-slim AS nethack-builder
RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential bison flex patch libncurses-dev ncurses-base ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*
COPY scripts/build-nethack.sh /usr/local/bin/build-nethack
COPY scripts/nethack-keypad.patch /usr/local/bin/nethack-keypad.patch
RUN /usr/local/bin/build-nethack /opt/fail2play/nethack

FROM rust:1.85-bookworm AS builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY match_schema.sql rotation.conf rotation.nt.conf ./
COPY src ./src
RUN cargo test --locked && cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends openssh-server passwd sqlite3 bubblewrap \
 && rm -rf /var/lib/apt/lists/*
COPY --from=builder /src/target/release/fail2play /usr/local/bin/fail2play
COPY --from=angband-builder /opt/fail2play/angband /opt/fail2play/angband
COPY --from=brogue-builder /opt/fail2play/brogue-ce /opt/fail2play/brogue-ce
COPY --from=nethack-builder /opt/fail2play/nethack /opt/fail2play/nethack
COPY scripts/build-nethack.sh /opt/fail2play/nethack/build-nethack.sh
COPY scripts/nethack-keypad.patch /opt/fail2play/nethack/nethack-keypad.patch
COPY LICENSE NOTICE /usr/local/share/doc/fail2play/
COPY sshd_config /etc/ssh/sshd_config
COPY schema.sql /usr/local/share/fail2play/schema.sql
COPY match_schema.sql /usr/local/share/fail2play/match_schema.sql
COPY entrypoint.sh /usr/local/bin/entrypoint
COPY scripts/rootless-entrypoint.sh /usr/local/bin/fail2play-rootless-entrypoint
COPY session.sh /usr/local/bin/fail2play-session
RUN chmod 0755 /usr/local/bin/entrypoint /usr/local/bin/fail2play /usr/local/bin/fail2play-session /usr/local/bin/fail2play-rootless-entrypoint \
 && useradd --no-create-home --home-dir /nonexistent --shell /usr/local/bin/fail2play-session visitor \
 && passwd -d visitor \
 && rm -f /etc/ssh/ssh_host_*_key /etc/ssh/ssh_host_*_key.pub
EXPOSE 2222
ENTRYPOINT ["/usr/local/bin/entrypoint"]
