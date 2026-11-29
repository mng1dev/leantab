.PHONY: build test run app install clean

build:
	cargo build

test:
	cargo test

run:
	cargo run

app:
	./scripts/package.sh

install:
	./scripts/install.sh

clean:
	cargo clean
	rm -rf dist
