use cosmic::cctk::{
    sctk::{
        self,
        output::{OutputHandler, OutputState},
        registry::{ProvidesRegistryState, RegistryState},
    },
    wayland_client::Connection,
    workspace::{WorkspaceHandler, WorkspaceState},
};

pub struct WaylandState {
    registry_state: RegistryState,
    workspace_state: WorkspaceState,
    output_state: OutputState,
    // groups: Vec<(WorkspaceGroup, Vec<String>)>,
}

impl WaylandState {
    pub fn new(registry_state: RegistryState, workspace_state: WorkspaceState, output_state: OutputState) -> Self {
        Self {
            registry_state,
            workspace_state,
            output_state
        }
    }

    pub fn handle_delta_scroll(&self, y: f32, target_output: &str) {
        let workspace_state = &self.workspace_state;

        // let group = {
        //     let output_name = &self.core.applet.output_name;
        //     self.state
        //         .groups
        //         .iter()
        //         .find(|(_, outputs)| outputs.iter().any(|output| output == output_name))
        // };

        // let Some((group, _)) = group else {
        //     return;
        // };

        let group = {
            workspace_state.workspace_groups().find(|group| {
                group.outputs.iter().any(|output| {
                    self.output_state
                        .info(output)
                        .is_some_and(|info| info.name.as_deref() == Some(target_output))
                })
            })
        };

        let Some(group) = group else {
            return;
        };

        // cosmic doesnt have their workspaces in order so we sort them
        let mut workspaces: Vec<_> = workspace_state
            .workspaces()
            .filter(|w| group.workspaces.contains(&w.handle))
            .collect();
        workspaces.sort_by(|a, b| a.coordinates.cmp(&b.coordinates));

        use cosmic::cctk::wayland_protocols::ext::workspace::v1::client::ext_workspace_handle_v1::State;
        let Some(current) = workspaces
            .iter()
            .position(|w| w.state.contains(State::Active))
        else {
            return;
        };

        let next = if y < 0. {
            current.checked_add(1)
        } else if y > 0. {
            current.checked_sub(1)
        } else {
            None
        };

        let Some(next) = next else {
            return;
        };

        if let Some(workspace) = workspaces.get(next) {
            workspace.handle.activate();
            if let Ok(manager) = workspace_state.workspace_manager().get() {
                manager.commit();
            }
        }
    }
}

impl WorkspaceHandler for WaylandState {
    fn workspace_state(&mut self) -> &mut WorkspaceState {
        &mut self.workspace_state
    }

    fn done(&mut self) {}
}

impl OutputHandler for WaylandState {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(
        &mut self,
        _conn: &Connection,
        _qh: &sctk::reexports::client::QueueHandle<Self>,
        _output: sctk::reexports::client::protocol::wl_output::WlOutput,
    ) {
        // self.groups = Self::get_groups(&self.workspace_state, &self.output_state);
    }

    fn update_output(
        &mut self,
        _conn: &Connection,
        _qh: &sctk::reexports::client::QueueHandle<Self>,
        _output: sctk::reexports::client::protocol::wl_output::WlOutput,
    ) {
    }

    fn output_destroyed(
        &mut self,
        _conn: &Connection,
        _qh: &sctk::reexports::client::QueueHandle<Self>,
        _output: sctk::reexports::client::protocol::wl_output::WlOutput,
    ) {
        // self.groups = Self::get_groups(&self.workspace_state, &self.output_state);
    }
}

impl ProvidesRegistryState for WaylandState {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }

    sctk::registry_handlers!(OutputState);
}

sctk::delegate_registry!(WaylandState);
cosmic::cctk::delegate_workspace!(WaylandState);
sctk::delegate_output!(WaylandState);

// impl WaylandState {
//     fn get_groups(
//         workspace_state: &WorkspaceState,
//         output_state: &OutputState,
//     ) -> Vec<(WorkspaceGroup, Vec<String>)> {
//         workspace_state
//             .workspace_groups()
//             .map(|group| {
//                 let group_output_names = group
//                     .outputs
//                     .iter()
//                     .map(|output| {
//                         output_state
//                             .info(output)
//                             .expect("failed to get info about workspace")
//                             .name
//                             .expect("missing name")
//                     })
//                     .collect::<Vec<_>>();

//                 (group.to_owned(), group_output_names)
//             })
//             .collect()
//     }
// }
