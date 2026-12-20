# desk_monitor developer, test and release tasks.
#
# Run `just` to list the recipes.

set shell := ["bash", "-uc"]

# Package version from Cargo.toml, used to name the bundle and the release zip.
version := `grep -m1 '^version' Cargo.toml | cut -d'"' -f2`

default:
    @just --list

check:
    cargo check --locked --all-targets

run:
    cargo run --locked

fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all --check

clippy:
    cargo clippy --locked --all-targets -- -D warnings

lint: fmt-check clippy

test:
    cargo test --locked --all-targets

# Fail if any direct dependency is not an exact `=` pin.
deps-check:
    #!/usr/bin/env bash
    set -euo pipefail
    python3 - <<'PY'
    import re
    import sys
    from pathlib import Path

    text = Path("Cargo.toml").read_text()
    ignored = {
        "name", "version", "edition", "rust-version", "description", "publish",
        "license", "path", "features", "level", "priority",
    }
    bad = []
    for line in text.splitlines():
        line = line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        key, rhs = line.split("=", 1)
        key = key.strip()
        if key in ignored or key.startswith("["):
            continue
        for value in re.findall(r'"([^"]+)"', rhs):
            if re.match(r"^\d", value) and not value.startswith("="):
                bad.append((key, value))
    if bad:
        print("non-exact pins:", bad)
        sys.exit(1)
    print("exact pins: ok")
    PY

# Fail on a licence outside the reviewed allowlist.
license-audit:
    #!/usr/bin/env bash
    set -euo pipefail
    metadata="$(mktemp)"
    trap 'rm -f "$metadata"' EXIT
    cargo metadata --locked --format-version 1 > "$metadata"
    python3 - "$metadata" <<'PY'
    import json
    import re
    import sys
    from pathlib import Path

    data = json.loads(Path(sys.argv[1]).read_text())
    allowed = {
        "MIT", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib",
        "Unicode-3.0", "MPL-2.0", "Unlicense", "CC0-1.0", "0BSD", "BSL-1.0",
        "MIT-0", "NCSA",
    }
    exceptions = {"LLVM-exception"}

    def tokens(expression):
        return re.findall(r"\(|\)|[A-Za-z0-9.+-]+", expression)

    def parse(expression):
        stream = tokens(expression)
        position = 0

        def peek():
            return stream[position] if position < len(stream) else None

        def take():
            nonlocal position
            token = peek()
            position += 1
            return token

        def atom():
            token = take()
            if token == "(":
                value = disjunction()
                if take() != ")":
                    raise ValueError(f"unbalanced expression: {expression}")
                return value
            if token is None:
                raise ValueError(f"empty expression: {expression}")
            if peek() == "WITH":
                take()
                exception = take()
                return token in allowed and exception in exceptions
            return token in allowed

        def conjunction():
            value = atom()
            while peek() == "AND":
                take()
                value = atom() and value
            return value

        def disjunction():
            value = conjunction()
            while peek() == "OR":
                take()
                value = conjunction() or value
            return value

        return disjunction()

    bad = []
    for pkg in data["packages"]:
        licence = pkg.get("license") or ""
        try:
            ok = parse(licence)
        except ValueError:
            ok = False
        if not ok:
            bad.append((pkg["name"], licence))
    if bad:
        print("disallowed licences:", bad)
        sys.exit(1)
    print("licences: ok")
    PY

# Build the unsigned, ad-hoc signed `.app` (no Apple account needed).
bundle:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build --locked --release
    app="target/bundle/desk_monitor.app"
    rm -rf "$app"
    mkdir -p "$app/Contents/MacOS"
    cp target/release/desk_monitor "$app/Contents/MacOS/desk_monitor"
    cat > "$app/Contents/Info.plist" <<PLIST
    <?xml version="1.0" encoding="UTF-8"?>
    <!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
    <plist version="1.0">
    <dict>
        <key>CFBundleIdentifier</key><string>io.iamajoe.desk_monitor</string>
        <key>CFBundleName</key><string>desk_monitor</string>
        <key>CFBundleExecutable</key><string>desk_monitor</string>
        <key>CFBundlePackageType</key><string>APPL</string>
        <key>CFBundleShortVersionString</key><string>{{version}}</string>
        <key>CFBundleVersion</key><string>{{version}}</string>
        <key>LSUIElement</key><true/>
    </dict>
    </plist>
    PLIST
    codesign --force -s - "$app"

# Zip the bundle into `dist/` for release.
release: bundle
    #!/usr/bin/env bash
    set -euo pipefail
    mkdir -p dist
    ditto -c -k --keepParent target/bundle/desk_monitor.app "dist/desk_monitor-{{version}}-macos-$(uname -m).zip"

# Build the docs; broken links or bare URLs in comments fail.
doc:
    RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps --document-private-items

# Type-check the platform stubs, which proves every platform keeps the same contract.
check-platforms:
    rustup target add x86_64-unknown-linux-gnu x86_64-pc-windows-msvc
    cargo check --locked --target x86_64-unknown-linux-gnu
    cargo check --locked --target x86_64-pc-windows-msvc

ci: deps-check lint test doc license-audit check-platforms
