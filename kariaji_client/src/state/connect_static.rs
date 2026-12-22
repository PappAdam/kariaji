use crate::state::{StateManager, StateTypeTrait};

#[derive(Debug, Default)]
pub struct ConnectStaticState {}

impl StateTypeTrait for ConnectStaticState {
    fn run(&mut self, state_manager: &mut StateManager) {
        if state_manager.resources.services.wifi.is_connected() {
            log::info!("Connected");
            state_manager.add_command(super::Command::RemoveState(state_manager.current_index));
            return;
        }
        let client_ssid = env!("HOTSPOT_SSID");
        let client_password = env!("HOTSPOT_PASSW");
        let _ = state_manager
            .resources
            .services
            .wifi
            .connect_to_network(client_ssid, client_password);

        log::info!("Connecting....");
    }
}
