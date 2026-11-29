set dotenv-load := false

name := 'cosmic-applet-dopple-render'
binary := 'dopple-render'
appid := 'io.github.k33wee.dopple_render'
prefix := '/usr'

_default:
    @just --list

build *args:
    cargo build --release --locked {{args}}

check:
    cargo fmt --check
    cargo clippy --locked --all-targets -- -D warnings
    cargo test --locked
    just test-viewer

test:
    cargo test --locked

# Viewer geometry tests with node's built-in runner (no dependencies).
test-viewer:
    if command -v node >/dev/null 2>&1; then \
        node --test viewer/tests/; \
    else echo "node not found; skipping viewer tests"; fi

run:
    cargo run --locked -- --standalone

install:
    install -Dm755 target/release/{{binary}} {{prefix}}/bin/{{name}}
    install -Dm644 resources/{{appid}}.desktop {{prefix}}/share/applications/{{appid}}.desktop
    install -Dm644 resources/{{appid}}.metainfo.xml {{prefix}}/share/metainfo/{{appid}}.metainfo.xml
    install -Dm644 resources/icon.svg {{prefix}}/share/icons/hicolor/scalable/apps/{{appid}}.svg
    install -Dm644 resources/icon.svg {{prefix}}/share/icons/hicolor/scalable/apps/{{appid}}-symbolic.svg
    [ -f LICENSE ] && install -Dm644 LICENSE {{prefix}}/share/licenses/{{appid}}/LICENSE || true
    -update-desktop-database {{prefix}}/share/applications
    -gtk-update-icon-cache -f {{prefix}}/share/icons/hicolor

uninstall:
    rm -f {{prefix}}/bin/{{name}}
    rm -f {{prefix}}/share/applications/{{appid}}.desktop
    rm -f {{prefix}}/share/metainfo/{{appid}}.metainfo.xml
    rm -f {{prefix}}/share/icons/hicolor/scalable/apps/{{appid}}.svg
    rm -f {{prefix}}/share/icons/hicolor/scalable/apps/{{appid}}-symbolic.svg
    rm -f {{prefix}}/share/licenses/{{appid}}/LICENSE

clean:
    cargo clean
