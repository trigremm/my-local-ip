# Build the Windows .exe in Docker; nothing is installed on the host.
IMAGE := rust:1-slim
.PHONY: exe run clean
exe:
	docker run --rm -v $(CURDIR):/src -w /src -e CARGO_HOME=/src/target/cargo $(IMAGE) sh -c '\
	  apt-get update -qq && apt-get install -y -qq gcc-mingw-w64-x86-64 >/dev/null && \
	  rustup target add x86_64-pc-windows-gnu && \
	  cargo build --release --target x86_64-pc-windows-gnu && \
	  mkdir -p dist && cp target/x86_64-pc-windows-gnu/release/my-local-ip.exe dist/ && \
	  chown -R $(shell id -u):$(shell id -g) target dist'
	@ls -l dist/my-local-ip.exe
run:
	docker run --rm -v $(CURDIR):/src -w /src -e CARGO_HOME=/src/target/cargo $(IMAGE) sh -c '\
	  cargo run --release; chown -R $(shell id -u):$(shell id -g) target'
clean:
	rm -rf target dist
