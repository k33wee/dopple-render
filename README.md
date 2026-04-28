---
Dopple Render
A modern Linux screen mirroring applet for instant mirroring and remote control, designed for the COSMIC desktop.  
No setup, no fuss:  
- Just run and click "Start Mirroring" in the panel.
- Copy the viewer URL and view/control from any device on your LAN!
---

Features

- Zero-config LAN screen sharing: Securely mirror your desktop to any browser in your network.
- Instant remote mouse/touch input: Control your desktop from phones, tablets, or other computers.
- No external servers or manual steps: All logic is in a single Rust app; even the viewer web UI is baked in.

---

Quick Start

1. Install Dependencies
   On a Debian/Ubuntu-based Linux system, run:
   sudo apt install \
    libpipewire-0.3-dev \
    libspa-0.2-dev \
    libgstreamer1.0-dev \
    libgstreamer-plugins-base1.0-dev \
    gstreamer1.0-plugins-base \
    gstreamer1.0-plugins-good \
    gstreamer1.0-tools \
    gstreamer1.0-libav \
    libinput-dev \
    libuinput-dev \
    libgtk-3-dev \
    libxcb1-dev \
    libxkbcommon-dev \
    pkg-config \
    build-essential \
    libssl-dev \
    libdbus-1-dev \
    libudev-dev \
    libclang-dev
   Your distribution may differ – package names may vary.
   Additionally, you need:

- Rust toolchain (Rust stable): Install Rust via rustup (https://rustup.rs)

2. Build & Run

# Clone and build the project

git clone https://github.com/yourusername/dopple-render.git
cd dopple-render
cargo build --release
cargo run 3. Usage

- Click the dopple-render panel icon and select "Start Mirroring".
- Copy the full Viewer URL shown in the applet popup (e.g., http://192.168.1.50:40011/?port=35259&api=40011).
- Open that link in any modern browser on any device in your LAN.
  Features:
- The viewer webpage auto-connects (no manual port entry needed).
- Mouse and touch inputs from the viewer are sent to your desktop instantly.

---

Linux Dependencies (Full List)
Your system must provide:

- PipeWire 0.3 (and dev headers): libpipewire-0.3-dev
- GStreamer 1.0 (runtime & dev headers, JPEG plugins):
  - libgstreamer1.0-dev
  - libgstreamer-plugins-base1.0-dev
  - gstreamer1.0-plugins-base, gstreamer1.0-plugins-good, gstreamer1.0-tools, gstreamer1.0-libav
- uinput (Linux input emulation): libuinput-dev
- GTK3 headers (for applet UI): libgtk-3-dev
- Other common build deps: pkg-config, build-essential, libssl-dev, libdbus-1-dev, libudev-dev, libxcb1-dev, libxkbcommon-dev, libspa-0.2-dev, libinput-dev, libclang-dev
  Check your distribution’s documentation for equivalents if using Fedora, Arch, etc.

---

Troubleshooting

- Make sure gst-launch-1.0 runs from your terminal (installed with GStreamer packages).
- If you see errors about PipeWire or missing D-Bus permissions:
  - Make sure you’re running under a Wayland session and have access to pipewire and portals (xdg-desktop-portal).
- If the viewer webpage shows "Failed to connect to stream", ensure your firewall allows the shown ports.

---

Development Notes

- The backend server and all web UI are served by the Rust applet (no Python, no Node required).
- See src/window.rs for main logic and viewer.html for the frontend.
- Technologies used: Rust, Axum, GStreamer, PipeWire portal, UInput, Cosmic/Cosmic-Widget.

---

License
