# Run all formatters
fmt: fmt-backend fmt-frontend

# Run all linters
lint: lint-backend lint-frontend

# Format backend code
fmt-backend:
    cargo fmt --all

# Lint backend code
lint-backend:
    cargo clippy -- -D warnings
    cargo test --test file_length

# Run all tests
test: test-backend

# Run backend tests
test-backend:
    cargo test
    cargo test --manifest-path libs/soundcloud-rs/Cargo.toml --lib

# Run backend in watch mode
backend:
    cargo watch -w src -w Cargo.toml -i "frontend/*" -x "run -- --serve"

# Format frontend code
fmt-frontend:
    cd frontend && yarn lint --fix

# Lint frontend code
lint-frontend:
    cd frontend && yarn lint

# Run frontend development server
frontend:
    cd frontend && yarn start

# Install git hooks
install-hooks:
    git config core.hooksPath .githooks

# Install all dependencies
install: install-hooks
    cargo fetch
    cd frontend && yarn install

# Build release binary with embedded frontend
dist:
    cargo build --release

# Alias for `dist`
build: dist
