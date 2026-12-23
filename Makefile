.PHONY: install

install:
	@set -eu; \
	mkdir -p "$$HOME/.local/bin"; \
	out=$$(nix build --no-link --print-out-paths); \
	install -m 0755 "$$out/bin/snippets" "$$HOME/.local/bin/snippets"; \
	echo "Installed snippets to $$HOME/.local/bin/snippets"
