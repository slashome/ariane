#!/usr/bin/make

.DEFAULT_GOAL := help
FILE_LIST = Makefile

EXTRA_PATH = $(wildcard /opt/homebrew/opt/node@26/bin $(HOME)/.rustup/toolchains/stable-aarch64-apple-darwin/bin)
export PATH := $(subst $() ,:,$(strip $(EXTRA_PATH) $(PATH)))
SHELL := env PATH=$(PATH) /bin/bash

VERSION ?=

help: ## Show this help
	@for file in $(FILE_LIST) ; do \
		grep -E '(^[a-zA-Z0-9_-]+:.*?##.*$$)|(^##)' $$file | \
		awk 'BEGIN {FS = ":.*?## "}; {printf "\033[32m%-42s\033[0m %s\n", $$1, $$2}' | \
		sed -e 's/\[32m##/[33m/'; \
	done

##
## Development
## -----------
##

web-install: ## Install the front's dependencies
	pnpm -C web install --frozen-lockfile

web-build: web-install ## Build the front into web/dist, which the binary embeds
	pnpm -C web build

build: web-build ## Build the release binary into target/release/ariane
	cargo build --release --locked

install: web-build ## Build the front, then install the binary into ~/.cargo/bin
	cargo install --path . --locked

uninstall: ## Remove the binary installed by `make install`
	cargo uninstall ariane

##
## Checks
## ------
##

check: check-rust check-web check-no-comments-outside-exceptions ## Run every check the CI runs

check-rust: ## Format, clippy and tests on the Rust side
	cargo fmt --check
	RUSTFLAGS="-D warnings" cargo clippy --all-targets
	cargo test

check-web: web-install ## Typecheck, lint (incl. no-comments-outside-exceptions), Feature-Sliced Design and tests on the front
	pnpm -C web typecheck
	pnpm -C web lint
	pnpm -C web lint:fsd
	pnpm -C web test --run

check-no-comments-outside-exceptions: ## Fail on a Rust/Makefile/shell/tools comment outside the license, external-bug, tool-directive or rustdoc exceptions
	./tools/check-no-comments.sh

##
## Release (Homebrew: brew install slashome/tap/ariane)
## -------
##

release-plan: ## Show what the next release would build and publish
	dist plan

release-generate: ## Regenerate .github/workflows/release.yml after a change to dist-workspace.toml
	dist generate

release: ## Bump to VERSION on a release branch and open its pull request into develop (make release VERSION=0.2.0)
	@test -n "$(VERSION)" || { echo "usage: make release VERSION=x.y.z"; exit 1; }
	@test -z "$$(git status --porcelain)" || { echo "the working tree is not clean"; exit 1; }
	@test "$$(git branch --show-current)" = develop || { echo "releases are cut from develop"; exit 1; }
	git pull --ff-only
	git switch -c "release/v$(VERSION)"
	sed -i '' 's/^version = ".*"$$/version = "$(VERSION)"/' Cargo.toml
	cargo update --workspace --offline
	git commit -am "chore(release): v$(VERSION)"
	git push -u origin "release/v$(VERSION)"
	gh pr create --base develop --title "Release v$(VERSION)" --body "Bump the version to $(VERSION). Once merged, run \`make release-tag VERSION=$(VERSION)\` to publish."

release-tag: ## Tag the merged release on develop and push the tag: the CI builds and publishes to the tap (make release-tag VERSION=0.2.0)
	@test -n "$(VERSION)" || { echo "usage: make release-tag VERSION=x.y.z"; exit 1; }
	git switch develop
	git pull --ff-only
	@grep -q '^version = "$(VERSION)"$$' Cargo.toml || { echo "develop is not at version $(VERSION): merge the release pull request first"; exit 1; }
	git tag "v$(VERSION)"
	git push origin "v$(VERSION)"

.PHONY: help web-install web-build build install uninstall check check-rust check-web check-no-comments-outside-exceptions release-plan release-generate release release-tag
