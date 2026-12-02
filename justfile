name := 'cosmic-applet-monochrome-workspaces'
appid := 'io.github.chocomilkest.MonochromeWorkspaces'
prefix := env('HOME') / '.local'

build:
    cargo build --release

run:
    COSMIC_PANEL_OUTPUT=HDMI-A-1 cargo run

install: build
    install -Dm755 target/release/{{name}} "{{prefix}}/bin/{{name}}"
    install -Dm644 resources/{{appid}}.desktop "{{prefix}}/share/applications/{{appid}}.desktop"

uninstall:
    rm -f "{{prefix}}/bin/{{name}}" "{{prefix}}/share/applications/{{appid}}.desktop"
