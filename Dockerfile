# use a fix version (not latest)
# no need to download rust env, its already pre-packaged
FROM rust:1.88-bookworm

# Copy everything
WORKDIR /app
COPY . .

# Build it I guess?
RUN cargo build --bin server
RUN chmod +x docker-entrypoint.sh

# add RUST_LOG for logging
ENV RUST_LOG=info

# Run the server
ENTRYPOINT ["/app/docker-entrypoint.sh"]    




