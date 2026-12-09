//! # Catalogue
//!
//! The io-free modules Ortie runs every coroutine on, declared once: the
//! network of the OAuth exchanges and the endpoint probes, the
//! environment of the proxy decision and of the configuration paths, the
//! files of the configuration, the programs of the secret commands, and
//! the clock of the device wait.
//!
//! An [`App`] is built from the account's [`NetView`]: the TLS settings
//! of its `tls` table, the proxy of the environment, and the deadlines
//! the connections always had. The configuration itself loads on an
//! `App` built from the default view, which opens no connection.

use std::{sync::Arc, time::Duration};

use io_free_hosts::net::view::NetView;

io_free::app! {
    net: io_free_hosts::net::std;
    env: io_free_hosts::env::std;
    fs: io_free_hosts::fs::std;
    process: io_free_hosts::process::std;
    time: io_free_hosts::time::std;
}

/// How long a read waits for the server before the exchange fails.
pub const NET_READ_TIMEOUT: Duration = Duration::from_secs(60);

/// The configuration an [`App`] is built from: the network settings it
/// shares.
#[derive(Debug, Default)]
pub struct AppConfig(pub Arc<NetView>);

impl AsRef<Arc<NetView>> for AppConfig {
    fn as_ref(&self) -> &Arc<NetView> {
        &self.0
    }
}

impl App<'static> {
    /// Builds the catalogue over `net`, lending the terminal to a secret
    /// command so that it can prompt.
    pub fn with_terminal(net: &Arc<NetView>) -> Self {
        let mut app = Self::new(&AppConfig(net.clone()));
        app.modules.process.terminal = true;
        app
    }
}
