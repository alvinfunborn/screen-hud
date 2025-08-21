pub mod plugin_state;
pub mod plugin;

pub use plugin_state::{
    load_all_plugins,
    init_all_plugins,
    list_loaded_plugins,
    is_plugin_ready,
};

pub use plugin::call_on_screenshot;

