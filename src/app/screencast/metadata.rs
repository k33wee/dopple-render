use ashpd::desktop::screencast::{SourceType, Stream};

#[derive(Debug, Clone)]
pub struct SelectedStream {
    pub node_id: u32,
    pub width: f64,
    pub height: f64,
    pub is_window: bool,
    pub stream_position: Option<(i32, i32)>,
}

pub fn extract_selected_stream(
    streams: &[Stream],
    info: &mut String,
) -> Result<SelectedStream, String> {
    let mut node_id: Option<u32> = None;
    let mut width = 1920.0;
    let mut height = 1080.0;
    let mut is_window = false;
    let mut stream_position = None;

    for stream in streams {
        let line = format!(
            "node={} size={:?} pos={:?}; ",
            stream.pipe_wire_node_id(),
            stream.size(),
            stream.position()
        );
        log::info!("Screencast stream: {}", line);
        info.push_str(&line);

        if node_id.is_none() {
            node_id = Some(stream.pipe_wire_node_id());
            if let Some(sz) = stream.size() {
                width = sz.0 as f64;
                height = sz.1 as f64;
            }
            if let Some(pos) = stream.position() {
                stream_position = Some(pos);
            }
            if let Some(st) = stream.source_type() {
                is_window = matches!(st, SourceType::Window);
            }
        }
    }

    let node_id = node_id.ok_or_else(|| "No streams available from portal".to_string())?;

    Ok(SelectedStream {
        node_id,
        width,
        height,
        is_window,
        stream_position,
    })
}
