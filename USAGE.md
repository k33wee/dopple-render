# COSMIC Screen Mirror - Usage Guide

## How to View the Stream

There are three ways to view your screen mirror stream:

### Method 1: Use the Built-in Browser Button (Easiest)

1. Start the applet and click "Start Mirroring"
2. Wait for the portal to complete
3. Click the applet icon again to open the popup
4. Click "Open in Browser" button
5. The MJPEG viewer will open automatically in your default browser

### Method 2: Manual Browser Access

1. Copy the URL shown in the applet popup (e.g., `http://127.0.0.1:35291`)
2. Open the viewer HTML file in your browser:
   - If installed: Open `~/.local/share/cosmic-mirror/viewer.html` in your browser
   - Or use the temp file: `file:///tmp/mjpeg_viewer.html`
3. Paste the URL into the input field and click "Connect"

### Method 3: Direct IMG Tag

Create a simple HTML file:

```html
<!DOCTYPE html>
<html>
<body>
    <h1>My Screen Mirror</h1>
    <img src="http://127.0.0.1:PORT" style="max-width: 100%;">
</body>
</html>
```

Replace `PORT` with the actual port number from the applet popup.

### Method 4: Command Line Testing

Test the stream with curl:

```bash
curl --http0.9 http://127.0.0.1:PORT | head -c 1000
```

You should see JPEG data and multipart boundaries if it's working.

## Installation

To install the viewer permanently:

```bash
mkdir -p ~/.local/share/cosmic-mirror
cp viewer.html ~/.local/share/cosmic-mirror/
```

## Troubleshooting

### Stream doesn't connect
- Make sure the applet shows "Sharing at http://127.0.0.1:PORT"
- Verify the gst-launch process is running: `ps aux | grep gst-launch`
- Check that nothing is blocking the port

### Browser shows error
- Try the viewer HTML instead of accessing the port directly
- Some browsers don't support MJPEG streams directly in the address bar
- Use the `<img src="...">` method instead

### Poor performance
- The stream uses JPEG encoding which is CPU-intensive
- Lower resolution screens will perform better
- Consider using a different quality setting (future enhancement)

## Technical Details

- **Format**: Motion JPEG (MJPEG) over HTTP
- **Transport**: TCP on localhost
- **Encoding**: JPEG per frame via GStreamer
- **Source**: PipeWire (via XDG Desktop Portal)
- **Port**: Randomly assigned ephemeral port (shown in UI)
