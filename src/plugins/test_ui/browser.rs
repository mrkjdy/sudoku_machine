use std::cell::RefCell;

use async_channel::Sender;
use bevy::prelude::*;
use bevy_remote::{
    builtin_methods::{BRP_GET_RESOURCE_METHOD, BRP_QUERY_METHOD},
    BrpMessage, BrpSender,
};
use js_sys::JSON;
use wasm_bindgen::prelude::*;

thread_local! {
    static BRP_SENDER: RefCell<Option<Sender<BrpMessage>>> = const { RefCell::new(None) };
}

pub fn browser_test_ui_plugin(app: &mut App) {
    app.add_systems(Startup, connect_bridge);
}

fn connect_bridge(sender: Res<BrpSender>) {
    BRP_SENDER.set(Some(sender.clone()));
}

/// Forwards the two supported read methods and resolves to their BRP result.
#[wasm_bindgen(js_name = brpRequest)]
pub async fn brp_request(method: String, params: JsValue) -> Result<JsValue, JsValue> {
    if !matches!(method.as_str(), BRP_QUERY_METHOD | BRP_GET_RESOURCE_METHOD) {
        return Err(JsError::new(&format!("Unsupported browser test BRP method: {method}")).into());
    }

    let params = if params.is_undefined() || params.is_null() {
        None
    } else {
        let json = JSON::stringify(&params)?
            .as_string()
            .ok_or_else(|| JsError::new("BRP parameters must be JSON serializable"))?;
        Some(serde_json::from_str(&json).map_err(|error| JsError::new(&error.to_string()))?)
    };
    let bridge = BRP_SENDER
        .with(|sender| sender.borrow().clone())
        .ok_or_else(|| JsError::new("The browser test BRP bridge is not ready"))?;

    let (sender, receiver) = async_channel::bounded(1);
    bridge
        .send(BrpMessage {
            method,
            params,
            sender,
        })
        .await
        .map_err(|_| JsError::new("The browser test BRP bridge is closed"))?;
    let result = receiver
        .recv()
        .await
        .map_err(|_| JsError::new("The browser test BRP request ended without a response"))?
        .map_err(|error| JsError::new(&format!("BRP {}: {}", error.code, error.message)))?;
    JSON::parse(&result.to_string())
}
