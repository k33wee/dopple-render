use super::state::WatcherState;
use cosmic_protocols::toplevel_info::v1::client::zcosmic_toplevel_info_v1;
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, protocol::wl_registry};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_list_v1;
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_manager_v1;

impl Dispatch<wl_registry::WlRegistry, ()> for WatcherState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _data: &(),
        _conn: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            if interface == "zcosmic_toplevel_info_v1" {
                let manager = registry
                    .bind::<zcosmic_toplevel_info_v1::ZcosmicToplevelInfoV1, _, _>(
                        name,
                        version,
                        qh,
                        (),
                    );
                state.cosmic_info = Some(manager);
            }

            if interface == "ext_foreign_toplevel_list_v1" {
                registry.bind::<ext_foreign_toplevel_list_v1::ExtForeignToplevelListV1, _, _>(
                    name,
                    version,
                    qh,
                    (),
                );
            }

            if interface == "zxdg_output_manager_v1" {
                let manager = registry.bind::<zxdg_output_manager_v1::ZxdgOutputManagerV1, _, _>(
                    name,
                    version,
                    qh,
                    (),
                );
                for output in &state.wl_outputs {
                    manager.get_xdg_output(output, qh, output.id());
                }
                state.xdg_output_manager = Some(manager);
            }

            if interface == "wl_output" {
                let output = registry.bind::<wayland_client::protocol::wl_output::WlOutput, _, _>(
                    name,
                    version,
                    qh,
                    (),
                );

                if let Some(manager) = &state.xdg_output_manager {
                    manager.get_xdg_output(&output, qh, output.id());
                }
                state.wl_outputs.push(output);
            }
        }
    }
}
