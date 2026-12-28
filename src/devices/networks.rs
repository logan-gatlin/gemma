use super::{Kind, LOOK, Shared};
use crate::network;
use serde_json::json;
use std::sync::Arc;

pub fn serve(shared: Arc<Shared>) {
    for need in shared.requests(Kind::Networks, LOOK) {
        if need.nothing() {
            continue;
        }
        let near = network::near();
        for port in need
            .devices
            .iter()
            .filter_map(|name| name.parse::<u16>().ok())
        {
            let list = near.iter().map(|network| {
                let shut = network::shut(network, "tcp", port);
                json!({ "name": network.name, "address": network.address, "shut": shut })
            });
            shared
                .state()
                .set(&format!("networks:{port}"), Some(list.collect()));
        }
    }
}
