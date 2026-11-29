//! Where a remote pointer event lands on the host.
//!
//! The viewer sends positions relative to the picture (`0.0..=1.0`). They are
//! mapped onto the logical rectangle of whatever was shared, then onto the axis
//! range both virtual devices advertise ([`ABS_MAX`]).
//!
//! All host geometry is in compositor logical pixels, which is also the space
//! the compositor maps absolute devices onto.

use crate::app::window_watcher::{PointerTargetMode, Rect};

/// Highest value the virtual devices' absolute axes accept.
pub const ABS_MAX: i32 = 32767;

/// What the portal reported about the shared stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamGeometry {
    /// Stream size as the portal advertised it. Since xdg-desktop-portal-cosmic
    /// 1.11 that is the monitor's physical mode size; earlier versions reported
    /// the logical size. Window streams carry the window's logical size.
    pub size: (i32, i32),
    /// Where the shared monitor sits in the output layout, if the portal knows.
    pub position: Option<(i32, i32)>,
    /// Whether a window rather than a monitor was shared.
    pub is_window: bool,
}

impl StreamGeometry {
    /// The rectangle the stream covers if its advertised size were logical.
    /// Only a fallback: see [`resolve_shared_source`].
    #[must_use]
    pub fn advertised_rect(&self) -> Rect {
        let (x, y) = self.position.unwrap_or((0, 0));
        Rect::new(x, y, self.size.0, self.size.1)
    }
}

/// Everything one event is mapped through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PointerGeometry {
    /// Logical rectangle the devices' `0..=ABS_MAX` range spans: the whole layout.
    pub device_space: Rect,
    /// Logical rectangle of the shared monitor, if it could be placed in the layout.
    pub shared_source: Option<Rect>,
    /// Logical rectangle of the window the user pinned as the pointer target.
    pub pinned_window: Option<Rect>,
    /// Whether the shared source is a window rather than a monitor.
    pub is_window_share: bool,
    /// Target the user chose in the applet.
    pub mode: PointerTargetMode,
}

impl PointerGeometry {
    /// Logical rectangle the viewer's relative coordinates refer to.
    ///
    /// A pinned window wins unless the user explicitly went back to the shared
    /// source. A window share with no known placement stretches over the layout,
    /// which is why window shares ask for a target window.
    #[must_use]
    pub fn source(&self) -> Rect {
        if self.mode != PointerTargetMode::SharedSource
            && let Some(window) = self.pinned_window
        {
            return window;
        }
        self.shared_source.unwrap_or(self.device_space)
    }
}

/// Device coordinates for a viewer position, rounded and clamped to `0..=ABS_MAX`.
#[must_use]
pub fn map_to_device(x: f64, y: f64, geometry: &PointerGeometry) -> (i32, i32) {
    let source = geometry.source();
    let space = geometry.device_space;
    (
        axis(x, source.x, source.width, space.x, space.width),
        axis(y, source.y, source.height, space.y, space.height),
    )
}

fn axis(relative: f64, origin: i32, extent: i32, space_origin: i32, space_extent: i32) -> i32 {
    let relative = relative.clamp(0.0, 1.0);
    let target = f64::from(origin) + relative * f64::from(extent.max(0));
    let space_origin = f64::from(space_origin);
    let space_extent = f64::from(space_extent.max(1));
    let within_space = (target - space_origin).clamp(0.0, space_extent);
    (within_space / space_extent * f64::from(ABS_MAX)).round() as i32
}

/// Logical rectangle of the shared monitor.
///
/// The portal's `size` cannot be trusted as a logical size, but the compositor
/// reports every output's logical rectangle. With one output the share can only
/// be that output; with several, the portal's logical `position` picks the one.
/// Without any layout the advertised size is assumed logical, which is what
/// older portals meant.
#[must_use]
pub fn resolve_shared_source(stream: &StreamGeometry, outputs: &[Rect]) -> Option<Rect> {
    if stream.is_window {
        return None;
    }

    let advertised = stream.advertised_rect();
    match outputs {
        [] => Some(advertised),
        [only] => Some(*only),
        _ => outputs
            .iter()
            .find(|output| {
                stream
                    .position
                    .is_some_and(|position| position == output.origin())
            })
            .copied()
            .or(Some(advertised)),
    }
}

#[cfg(test)]
mod tests {
    use super::{ABS_MAX, PointerGeometry, StreamGeometry, map_to_device, resolve_shared_source};
    use crate::app::window_watcher::{PointerTargetMode, Rect};

    /// This machine: a 3440x1440 monitor at 125 %, as the portal now advertises it.
    const SCALED_STREAM: StreamGeometry = StreamGeometry {
        size: (3440, 1440),
        position: Some((0, 0)),
        is_window: false,
    };
    const SCALED_OUTPUT: Rect = Rect::new(0, 0, 2752, 1152);

    fn geometry(stream: &StreamGeometry, outputs: &[Rect]) -> PointerGeometry {
        PointerGeometry {
            device_space: Rect::bounding_box(outputs).unwrap_or_else(|| stream.advertised_rect()),
            shared_source: resolve_shared_source(stream, outputs),
            pinned_window: None,
            is_window_share: stream.is_window,
            mode: PointerTargetMode::AwaitingSelection,
        }
    }

    /// Where the compositor would put a device value, in logical pixels.
    fn compositor_position(value: i32, space: Rect, axis: bool) -> f64 {
        let (origin, extent) = if axis {
            (space.x, space.width)
        } else {
            (space.y, space.height)
        };
        f64::from(origin) + f64::from(value) / f64::from(ABS_MAX) * f64::from(extent)
    }

    #[test]
    fn scaled_monitor_is_mapped_through_its_logical_size_not_the_stream_size() {
        let g = geometry(&SCALED_STREAM, &[SCALED_OUTPUT]);

        assert_eq!(g.shared_source, Some(SCALED_OUTPUT));
        assert_eq!(map_to_device(0.5, 0.5, &g), (16384, 16384));
        // The right edge must be reachable exactly, not 25 % early.
        assert_eq!(map_to_device(0.8, 0.8, &g), (26214, 26214));
        assert_eq!(map_to_device(1.0, 1.0, &g), (ABS_MAX, ABS_MAX));
    }

    #[test]
    fn logical_stream_size_from_older_portals_maps_identically() {
        let legacy = StreamGeometry {
            size: SCALED_OUTPUT.size(),
            ..SCALED_STREAM
        };

        for x in [0.0, 0.1, 0.5, 0.73, 1.0] {
            for y in [0.0, 0.25, 0.5, 0.99, 1.0] {
                assert_eq!(
                    map_to_device(x, y, &geometry(&legacy, &[SCALED_OUTPUT])),
                    map_to_device(x, y, &geometry(&SCALED_STREAM, &[SCALED_OUTPUT])),
                    "({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn every_device_value_round_trips_to_within_half_a_logical_pixel() {
        let outputs = [SCALED_OUTPUT, Rect::new(2752, 0, 1920, 1080)];
        let g = geometry(&SCALED_STREAM, &outputs);
        let space = g.device_space;

        for step in 0..=200 {
            let x = f64::from(step) / 200.0;
            let (abs_x, _) = map_to_device(x, 0.0, &g);
            let expected = SCALED_OUTPUT.x as f64 + x * SCALED_OUTPUT.width as f64;
            assert!(
                (compositor_position(abs_x, space, true) - expected).abs() <= 0.5,
                "x={x}: {} vs {expected}",
                compositor_position(abs_x, space, true)
            );
        }
        for step in 0..=200 {
            let y = f64::from(step) / 200.0;
            let (_, abs_y) = map_to_device(0.0, y, &g);
            let expected = SCALED_OUTPUT.y as f64 + y * SCALED_OUTPUT.height as f64;
            assert!(
                (compositor_position(abs_y, space, false) - expected).abs() <= 0.5,
                "y={y}"
            );
        }
    }

    #[test]
    fn axes_are_rounded_rather_than_truncated() {
        let g = geometry(&SCALED_STREAM, &[SCALED_OUTPUT]);
        // 0.5 * 2752 / 2752 * 32767 = 16383.5
        assert_eq!(map_to_device(0.5, 0.0, &g).0, 16384);
        // 1/3 of the width: 32767 / 3 = 10922.33
        assert_eq!(map_to_device(1.0 / 3.0, 0.0, &g).0, 10922);
    }

    #[test]
    fn out_of_range_and_non_finite_values_clamp_to_the_edges() {
        let g = geometry(&SCALED_STREAM, &[SCALED_OUTPUT]);

        assert_eq!(map_to_device(-1.0, 2.0, &g), (0, ABS_MAX));
        assert_eq!(map_to_device(f64::NAN, f64::INFINITY, &g), (0, ABS_MAX));
    }

    #[test]
    fn pinned_window_is_mapped_into_and_offset_within_the_layout() {
        let outputs = [SCALED_OUTPUT, Rect::new(2752, 0, 1920, 1080)];
        let window = Rect::new(100, 200, 1280, 720);
        let mut g = geometry(&SCALED_STREAM, &outputs);
        g.mode = PointerTargetMode::Window;
        g.pinned_window = Some(window);

        assert_eq!(g.source(), window);
        // (100, 200) logical inside a 4672x1152 layout.
        assert_eq!(map_to_device(0.0, 0.0, &g), (701, 5689));
        // (1380, 920) logical.
        assert_eq!(map_to_device(1.0, 1.0, &g), (9679, 26168));
    }

    #[test]
    fn awaiting_selection_still_honors_a_pinned_window() {
        let mut g = geometry(&SCALED_STREAM, &[SCALED_OUTPUT]);
        g.pinned_window = Some(Rect::new(100, 100, 1000, 1000));
        g.mode = PointerTargetMode::AwaitingSelection;

        assert_eq!(g.source(), Rect::new(100, 100, 1000, 1000));
    }

    #[test]
    fn shared_source_mode_overrides_a_stale_pinned_window() {
        let mut g = geometry(&SCALED_STREAM, &[SCALED_OUTPUT]);
        g.pinned_window = Some(Rect::new(100, 100, 1000, 1000));
        g.mode = PointerTargetMode::SharedSource;

        assert_eq!(g.source(), SCALED_OUTPUT);
    }

    #[test]
    fn window_share_without_a_target_stretches_over_the_layout() {
        let window_share = StreamGeometry {
            size: (1280, 720),
            position: None,
            is_window: true,
        };
        let outputs = [SCALED_OUTPUT, Rect::new(2752, 0, 1920, 1080)];
        let g = geometry(&window_share, &outputs);

        assert_eq!(g.shared_source, None);
        assert_eq!(map_to_device(0.0, 0.0, &g), (0, 0));
        assert_eq!(map_to_device(1.0, 1.0, &g), (ABS_MAX, ABS_MAX));
    }

    #[test]
    fn layout_extending_left_of_the_origin_keeps_the_monitor_share_exact() {
        let outputs = [Rect::new(-1920, 0, 1920, 1080), SCALED_OUTPUT];
        let stream = SCALED_STREAM;
        let g = geometry(&stream, &outputs);

        assert_eq!(
            g.device_space,
            Rect::new(-1920, 0, 1920 + SCALED_OUTPUT.width, 1152)
        );
        // The share starts at logical (0, 0), which is 1920 px into the device space.
        let (x0, _) = map_to_device(0.0, 0.0, &g);
        assert_eq!(x0, (1920.0 / 4672.0 * f64::from(ABS_MAX)).round() as i32);
        assert_eq!(map_to_device(1.0, 1.0, &g), (ABS_MAX, ABS_MAX));
    }

    #[test]
    fn resolve_shared_source_matches_outputs_by_portal_position() {
        let left = Rect::new(-1920, 0, 1920, 1080);
        let right = Rect::new(0, 0, 2752, 1152);
        let stream = StreamGeometry {
            position: Some((-1920, 0)),
            ..SCALED_STREAM
        };

        assert_eq!(resolve_shared_source(&stream, &[left, right]), Some(left));
    }

    #[test]
    fn resolve_shared_source_falls_back_to_the_advertised_rect() {
        let other = Rect::new(0, 0, 1920, 1080);
        let elsewhere = StreamGeometry {
            position: Some((5000, 0)),
            ..SCALED_STREAM
        };

        // No layout at all.
        assert_eq!(
            resolve_shared_source(&SCALED_STREAM, &[]),
            Some(Rect::new(0, 0, 3440, 1440))
        );
        // Several outputs and none where the portal says: nothing better is known.
        assert_eq!(
            resolve_shared_source(&elsewhere, &[other, SCALED_OUTPUT]),
            Some(Rect::new(5000, 0, 3440, 1440))
        );
        // Unplaced monitor share with one output: that output.
        let unplaced = StreamGeometry {
            position: None,
            ..SCALED_STREAM
        };
        assert_eq!(resolve_shared_source(&unplaced, &[other]), Some(other));
    }

    #[test]
    fn resolve_shared_source_never_places_a_window_share() {
        let window_share = StreamGeometry {
            size: (1280, 720),
            position: None,
            is_window: true,
        };

        assert_eq!(resolve_shared_source(&window_share, &[SCALED_OUTPUT]), None);
        assert_eq!(resolve_shared_source(&window_share, &[]), None);
    }
}
