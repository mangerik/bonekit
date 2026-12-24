# Builds for Windows and Linux on any computer, see installers.sh. An old Ubuntu, because the editor runs on every Linux
# that is at least as new as the one that built it.
FROM ubuntu:22.04
RUN apt-get update -q && apt-get install -qy --no-install-recommends ca-certificates curl gcc libc6-dev gcc-x86-64-linux-gnu libc6-dev-amd64-cross gcc-mingw-w64-x86-64 nsis zip && rm -rf /var/lib/apt/lists/*
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.100.1 -t x86_64-pc-windows-gnu -t x86_64-unknown-linux-gnu -t x86_64-unknown-linux-musl
ENV PATH=/root/.cargo/bin:$PATH \
	CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc \
	CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=x86_64-linux-gnu-gcc
