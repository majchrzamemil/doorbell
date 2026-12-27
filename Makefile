IP ?= doorbell
PI_USER ?= emil
PI_TARGET ?= aarch64-unknown-linux-musl

build-doorbell:
	cargo build --package doorbell --release --target $(PI_TARGET)

build-client:
	cargo build --package client --release

deploy-doorbell: build-doorbell
	scp target/$(PI_TARGET)/release/doorbell $(PI_USER)@$(IP):/tmp/doorbell.new
	scp deploy/doorbell.service $(PI_USER)@$(IP):/tmp/doorbell.service
	ssh -t $(PI_USER)@$(IP) 'sudo install -m 0755 /tmp/doorbell.new /usr/local/bin/doorbell && sudo install -m 0644 /tmp/doorbell.service /etc/systemd/system/doorbell.service && rm -f /tmp/doorbell.new /tmp/doorbell.service && sudo systemctl daemon-reload && sudo systemctl enable doorbell && sudo systemctl restart doorbell'

install-client: build-client
	install -Dm755 target/release/client $(HOME)/.local/bin/doorbell-client
	install -Dm644 client/doorbell-223669.mp3 $(HOME)/.local/share/doorbell-client/doorbell-223669.mp3
	install -Dm644 deploy/doorbell-client.service $(HOME)/.config/systemd/user/doorbell-client.service
	systemctl --user daemon-reload
	systemctl --user enable --now doorbell-client

run-client:
	cargo run --package client --release
