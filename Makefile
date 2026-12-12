# Task runner for k8s-practice. The CLI itself is `practice` (Rust).
PRACTICE := ./target/debug/practice

.PHONY: help build install cluster cluster-status cluster-delete test test-unit test-framework test-exercises lint clean

help:
	@echo "make build            Build the practice CLI (target/debug/practice)"
	@echo "make install          Install the practice CLI to ~/.cargo/bin"
	@echo "make cluster          Create the practice kind cluster"
	@echo "make cluster-status   Show cluster status"
	@echo "make cluster-delete   Delete the practice cluster"
	@echo "make test             Unit tests + framework tests + exercise tests (needs the cluster)"
	@echo "make test-unit        Unit tests only (no cluster needed)"
	@echo "make test-framework   CLI integration tests against the cluster"
	@echo "make test-exercises   Regression tests of all exercises (IDS='ckad-001 ...' to limit)"
	@echo "make lint             cargo fmt --check, clippy and bash -n on all scripts"

build:
	cargo build

install:
	cargo install --path . --locked

cluster: build
	$(PRACTICE) cluster create

cluster-status: build
	$(PRACTICE) cluster status

cluster-delete: build
	$(PRACTICE) cluster delete

test: test-unit test-framework test-exercises

test-unit:
	cargo test

test-framework: build
	bash tests/framework/run.sh

test-exercises: build
	bash tests/exercises/run.sh $(IDS)

lint:
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings
	@find lib exercises tests -name '*.sh' -print0 | xargs -0 -n1 bash -n && echo "bash -n: ok"

clean:
	cargo clean
