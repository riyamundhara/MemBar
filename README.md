# MemBar (macOS)

A lightweight, native-feeling macOS menu bar application written in Rust that monitors system memory usage. It features a "Docker-style" dropdown panel with a frosted glass background and detailed memory statistics.

## Features

- **Menu Bar Stats**: Shows real-time memory usage (in GB) directly in the menu bar.
- **Detailed Dropdown**: Click the menu bar icon to reveal a detailed dashboard.
  - **Visual Breakdown**: Donut chart showing Active, Wired, and Compressed memory.
  - **Detailed Stats**: Exact values and percentages for different memory types.
  - **Swap & Pressure**: Monitors memory pressure and swap usage.
- **Native UI**:
  - Uses native macOS `NSVisualEffectView` for a true frosted glass/blur background.
  - "Accessory" activation policy (no Dock icon).
  - Hides automatically when focus is lost.

## Prerequisites

- **Rust**: You need the Rust toolchain installed. [Install Rust](https://www.rust-lang.org/tools/install).
- **macOS**: This application is specifically designed for macOS (uses AppKit and Mach kernel APIs).

## Building and Running

1.  **Build the project**:

    ```bash
    cargo build --release
    ```

2.  **Bundle the application**:
    The project includes a `bundle.sh` script to create a proper macOS `.app` bundle. This is necessary for the app to function correctly as a menu bar accessory without a Dock icon.

    ```bash
    chmod +x bundle.sh
    ./bundle.sh
    ```

3.  **Run**:
    ```bash
    open "target/release/MemBar.app"
    ```

## Packaging (.app / .dmg)

- **Create a `.app`**: `./bundle.sh` produces `target/release/MemBar.app`.
- **Create a drag-and-drop `.dmg`**:

  ```bash
  chmod +x package.sh
  ./package.sh
  ```

  Output: `target/release/MemBar.dmg`

## Development

To run in development mode (note: some window behaviors like Dock suppression might behave differently outside a bundle):

```bash
cargo run
```

## Contributing & Feature Requests

This project is open to new feature requests and contributions.

- **Feature requests / bugs**: Open an issue with a clear description, your macOS version, and any screenshots/logs that help reproduce the behavior.
- **Pull requests**: Small, focused PRs are easiest to review. Please run `cargo fmt` and `cargo clippy` and include a brief description of how you tested the change (dev run and/or `.app` bundle).
