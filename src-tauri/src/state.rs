//! App state: the config and the runtimes that the domain crates own.
use crate::watch::{self, Watcher};
use icm_agent::{AgentRuntime, TermRuntime};
use icm_core::{noop_sink, Config, Ctx, EventSink};
use std::sync::{Mutex, RwLock};

pub struct AppState {
    pub config: RwLock<Config>,
    pub agent: AgentRuntime,
    pub term: TermRuntime,
    pub watcher: Mutex<Option<Watcher>>,
    pub sink: EventSink,
}

impl Default for AppState {
    fn default() -> Self {
        Self::new(Config::default(), noop_sink())
    }
}

impl AppState {
    pub fn new(config: Config, sink: EventSink) -> Self {
        Self {
            config: RwLock::new(config),
            agent: AgentRuntime::default(),
            term: TermRuntime::default(),
            watcher: Mutex::new(None),
            sink,
        }
    }

    /// A context with a copy of the current config and the event sink.
    pub fn ctx(&self) -> Ctx {
        Ctx::new(self.config(), self.sink.clone())
    }

    pub fn config(&self) -> Config {
        self.config.read().unwrap_or_else(|p| p.into_inner()).clone()
    }

    pub fn set_config(&self, c: Config) {
        *self.config.write().unwrap_or_else(|p| p.into_inner()) = c;
    }

    /// (Re)starts the file watcher on the current workspace root. A failed
    /// watch is logged; the app still works, it only misses outside edits.
    pub fn restart_watcher(&self) -> bool {
        let mut slot = self.watcher.lock().unwrap_or_else(|p| p.into_inner());
        *slot = None;
        match watch::start(&self.config().root, self.sink.clone(), watch::DEBOUNCE) {
            Ok(w) => {
                *slot = Some(w);
                true
            }
            Err(e) => {
                eprintln!("icm-epic: no file watcher: {e}");
                false
            }
        }
    }
}

/// Loads the config. A broken `config.json` must not stop the app: it logs
/// the error and uses the defaults for the same folders.
pub fn load_config() -> Config {
    match Config::load() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("icm-epic: config error, using defaults: {e}");
            let user_home = std::env::var_os("HOME")
                .map(std::path::PathBuf::from)
                .unwrap_or_default();
            let home = std::env::var_os("ICM_HOME")
                .map(Into::into)
                .unwrap_or_else(|| user_home.join(".icm"));
            let root = std::env::var_os("ICM_ROOT")
                .map(Into::into)
                .unwrap_or_else(|| user_home.join("ICM"));
            Config::defaults(home, root)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex as M};

    #[test]
    fn ctx_carries_config_and_sink() {
        let got: Arc<M<Vec<&'static str>>> = Arc::default();
        let g = got.clone();
        let st = AppState::new(
            Config::defaults(PathBuf::from("/h"), PathBuf::from("/w")),
            Arc::new(move |e: icm_core::AppEvent| g.lock().unwrap().push(e.name())),
        );
        let ctx = st.ctx();
        assert_eq!(ctx.epics_dir(), PathBuf::from("/w/epics"));
        ctx.emit(icm_core::AppEvent::WorkspaceChanged { epic: None });
        assert_eq!(*got.lock().unwrap(), vec!["workspace://changed"]);
    }

    #[test]
    fn set_config_replaces_the_copy() {
        let st = AppState::default();
        let mut c = st.config();
        c.pr_base = "dev".into();
        st.set_config(c);
        assert_eq!(st.ctx().config.pr_base, "dev");
    }
}
