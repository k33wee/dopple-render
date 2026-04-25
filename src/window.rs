use cosmic::iced::{Command, Element, Subscription};
use cosmic::applet::{self, AppletModel};
use ashpd::desktop::screencast::ScreencastProxy;

#[derive(Default)]
pub struct Window {
    capturing: bool,
    error: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Message {
    StartMirror,
    MirrorReady(Result<(), String>),
}

impl AppletModel for Window {
    type Message = Message;

    fn update(&mut self, message: Self::Message, _token: applet::Token) -> Command<Self::Message> {
        match message {
            Message::StartMirror => {
                self.capturing = true;
                Command::perform(request_screencast(), Message::MirrorReady)
            },
            Message::MirrorReady(Ok(())) => {
                self.capturing = false;
                self.error = None;
                Command::none()
            },
            Message::MirrorReady(Err(e)) => {
                self.capturing = false;
                self.error = Some(e);
                Command::none()
            },
        }
    }

    fn view(&self, _token: applet::Token) -> Element<'_, Self::Message> {
        use cosmic::iced::{button, column, text, Length};
        let content = column![
            if self.capturing {
                text("Mirroring...")
            } else {
                button("Start Mirroring").on_press(Message::StartMirror)
            },
            if let Some(e) = &self.error {
                text(format!("Error: {}", e))
            } else {
                text("")
            }
        ].width(Length::Shrink).spacing(16);
        content.into()
    }
}

use ashpd::desktop::screencast::{CursorMode, SourceType};

async fn request_screencast() -> Result<(), String> {
    let proxy = ScreencastProxy::new().await.map_err(|e| format!("Failed to create proxy: {}", e))?;
    // Step 1: Create screencast session
    let session = proxy
        .create_session(|_| {})
        .await.map_err(|e| format!("Failed to create session: {}", e))?;
    // Step 2: Select sources (monitor)
    proxy
        .select_sources(&session, |b| {
            b.types(SourceType::Monitor)
                .multiple(false)
                .cursor_mode(CursorMode::Hidden)
        })
        .await
        .map_err(|e| format!("Failed to select source: {}", e))?;
    // Step 3: Start the session and get streams
    let started = proxy
        .start(&session)
        .await
        .map_err(|e| format!("Failed to start session: {}", e))?;
    let streams = started.streams();
    if streams.is_empty() {
        return Err("No streams returned from portal".into());
    }
    // Log all nodes and try to connect to the first for MVP
    for (i, stream) in streams.iter().enumerate() {
        log::info!("Stream {}: PipeWire node_id: {} ({:?})", i, stream.node_id(), stream); // node_id is u32, use for pipewire
    }

    // Minimal connect to the first stream node_id for MVP (if possible). For now, just try to connect and log.
    if let Some(node_id) = streams[0].node_id() {
        use pipewire::{main_loop::MainLoop, context::Context, stream::{Stream, Direction, StreamFlags}, Error};
        use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};

        if let Err(e) = pipewire::init() {
            return Err(format!("Failed to init pipewire: {}", e));
        }
        let mainloop = MainLoop::new().map_err(|e| format!("PipeWire MainLoop: {}", e))?;
        let context = Context::new(&mainloop).map_err(|e| format!("PipeWire Context: {}", e))?;
        let core = context.connect(None).map_err(|e| format!("PipeWire Core: {}", e))?;

        // Set up an atomic frame counter to share with callback
        let frame_counter = Arc::new(AtomicUsize::new(0));
        let counter_clone = frame_counter.clone();
        // Create the stream
        let pw_stream = Stream::new(&core, "RemoteStream", Direction::Input, StreamFlags::empty(), None).map_err(|e| format!("PW Stream: {}", e))?;
        // Attach a listener for process callback (invoked when new data is available)
        let _listener = pw_stream.add_local_listener().process(move |_| {
            counter_clone.fetch_add(1, Ordering::SeqCst);
            log::info!("PipeWire frame received! Total so far: {}", counter_clone.load(Ordering::SeqCst));
            // Get the buffer (for demo, just log)
            if let Some(buffer) = pw_stream.dequeue_buffer() {
                log::info!("Got PipeWire buffer with {} metas and {} datas", buffer.metas().len(), buffer.datas().len());
            }
        }).register();

        // Connect to node
        match pw_stream.connect(Direction::Input, Some(node_id), StreamFlags::empty(), &mut []) {
            Ok(()) => log::info!("PipeWire Stream connected to node {}!", node_id),
            Err(e) => {
                log::error!("PipeWire failed to connect to node {}: {}", node_id, e);
                return Err(format!("PipeWire failed to connect: {}", e));
            },
        }
        // Run the mainloop in a background thread so the process callback can be called
        std::thread::spawn(move || {
            log::info!("PipeWire mainloop running");
            mainloop.run();
        });
    } else {
        log::error!("First stream has no valid node_id from portal!");
        return Err("First portal stream missing node_id".into());
    }
    Ok(())
}
